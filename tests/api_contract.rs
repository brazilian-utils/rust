//! brazilian-utils API contract harness.
//!
//! Runs the language-agnostic conformance suite vendored in `api-contract/` (see its README.md)
//! against this crate: one test per case, named by the case id.
//!
//! This is a `harness = false` test target (see `[[test]] name = "api_contract"` in Cargo.toml):
//! stable Rust cannot register tests at run time, so `main` below is a tiny libtest look-alike that
//! prints one `test <case id> ... ok | FAILED | ignored, <reason>` line per case and exits non-zero
//! on failure. It understands the usual arguments: `cargo test --test api_contract -- <filter>`,
//! `--exact`, `--skip <filter>`, `--list`.
//!
//! Maintaining it: when a contract function is implemented, add one line to `registry()`.
//! Set `API_CONTRACT_NETWORK=1` to also run the cases of network functions, and
//! `API_CONTRACT_NO_SKIP=1` to ignore `skip.json` and see every case that does not pass.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use brazilian_utils::{
    area_code, bank, bank_account, boleto, caepf, cbo, cei, cep, certidao, cest, cfop, cid10,
    class_trib, cnae, cnh, cno, cnpj, cns, cpf, credit_card, csosn, cst, cst_ibs_cbs, currency,
    date_utils, email, gtin, iban, ie, isbn, legal_nature, legal_process, license_plate,
    municipality, nbs, ncm, nfe_key, nfse_key, number, passport, phone, pis, pix_key, pix_payload,
    registro_profissional, renavam, service_item, state, suframa, text, vin, voter_id,
};
use chrono::NaiveDate;
use serde_json::{json, Map, Value};

// ---------------------------------------------------------------------------------------------
// Registry: contract function id -> this crate's implementation.
// ---------------------------------------------------------------------------------------------

/// Why a call produced no value.
enum CallError {
    /// The lib failed the idiomatic way (`Err`, or a panic): what `throws: true` expects.
    Threw(String),
    /// The case's arguments cannot be passed to this lib's signature (a registry limitation,
    /// never counted as "throws").
    BadArgs(String),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            CallError::Threw(why) => write!(f, "an error ({why})"),
            CallError::BadArgs(why) => write!(f, "unsupported arguments ({why})"),
        }
    }
}

type Outcome = Result<Value, CallError>;
type Adapter = fn(&[Value]) -> Outcome;

fn registry() -> BTreeMap<&'static str, Adapter> {
    let entries: Vec<(&'static str, Adapter)> = vec![
        // areaCode
        ("areaCode.getByMunicipalityCode", |a| {
            ok(area_code::get_by_municipality_code(&code(a, 0)?))
        }),
        ("areaCode.getInfo", |a| {
            ok(area_code::get_info_from_str(&code(a, 0)?).map(|i| {
                json!({
                    "areaCode": i.area_code, "stateCode": i.state_code, "stateName": i.state_name,
                    "regionCode": i.region_code, "regionName": i.region_name,
                    "stateCodes": i.state_codes,
                })
            }))
        }),
        ("areaCode.listByState", |a| {
            ok(area_code::list_by_state(s(a, 0)?))
        }),
        // bank
        ("bank.getByCode", |a| {
            ok(bank::get_by_code(&code(a, 0)?).map(bank_json))
        }),
        ("bank.getByIspb", |a| {
            ok(bank::get_by_ispb(&code(a, 0)?).map(bank_json))
        }),
        ("bank.list", |a| {
            none(a)?;
            list(bank::list(), bank_json)
        }),
        // bankAccount
        ("bankAccount.isValid", |a| {
            let p = Fields::required(a, 0, &["bankCode", "agency", "account", "digit"])?;
            ok(bank_account::is_valid(
                &bank_account::IsValidBankAccountParams {
                    bank_code: p.string("bankCode")?,
                    agency: p.string("agency")?,
                    account: p.string("account")?,
                    digit: p.string("digit")?,
                },
            ))
        }),
        // boleto
        ("boleto.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = boleto::FormatBoletoOptions { pad: o.opt("pad")? };
            ok(boleto::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("boleto.generate", |a| {
            let p = Fields::optional(a, 0, &["type"])?;
            let boleto_type = p.opt_string("type")?;
            let params = boleto::GenerateBoletoParams { boleto_type };
            ok(boleto::generate_with_params(Some(params)))
        }),
        ("boleto.getInfo", |a| {
            let o = Fields::optional(a, 1, &["referenceDate"])?;
            ok(
                boleto::get_info(s(a, 0)?, o.opt_date("referenceDate")?).map(|i| {
                    json!({
                        "amount": i.amount, "expirationDate": i.expiration_date.map(date),
                        "bankCode": i.bank_code, "ispb": i.ispb, "type": i.boleto_type,
                        "segment": i.segment, "value": i.value,
                        "hasEffectiveValue": i.has_effective_value,
                    })
                }),
            )
        }),
        ("boleto.isValid", |a| ok(boleto::is_valid(s(a, 0)?))),
        ("boleto.parse", |a| ok(boleto::parse(&code(a, 0)?))),
        // caepf
        ("caepf.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = caepf::FormatCaepfOptions { pad: o.opt("pad")? };
            ok(caepf::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("caepf.isValid", |a| ok(caepf::is_valid(&code(a, 0)?))),
        ("caepf.parse", |a| ok(caepf::parse(&code(a, 0)?))),
        // cbo
        ("cbo.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = cbo::FormatCboOptions { pad: o.opt("pad")? };
            ok(cbo::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("cbo.get", |a| {
            ok(cbo::get(&code(a, 0)?).map(|i| entry(i.code, i.description)))
        }),
        ("cbo.isValid", |a| ok(cbo::is_valid(&code(a, 0)?))),
        ("cbo.parse", |a| ok(cbo::parse(&code(a, 0)?))),
        // cei
        ("cei.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = cei::FormatCeiOptions { pad: o.opt("pad")? };
            ok(cei::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("cei.isValid", |a| ok(cei::is_valid(&code(a, 0)?))),
        ("cei.parse", |a| ok(cei::parse(&code(a, 0)?))),
        // cep
        ("cep.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = cep::FormatCepOptions { pad: o.opt("pad")? };
            ok(cep::format(&code(a, 0)?, Some(options)))
        }),
        ("cep.generate", |a| {
            none(a)?;
            ok(cep::generate())
        }),
        ("cep.getAddressInfo", |a| {
            let o = Fields::optional(a, 1, &["providers", "timeoutMs"])?;
            let options = cep::GetAddressInfoOptions {
                providers: o.opt("providers")?,
                timeout_ms: o.opt("timeoutMs")?,
            };
            match cep::get_address_info(&code(a, 0)?, Some(options)) {
                Ok(address) => ok(address),
                Err(error) => Err(CallError::Threw(error.to_string())),
            }
        }),
        ("cep.getInfoByAddress", |a| {
            let p = Fields::required(a, 0, &["federalUnit", "city", "street"])?;
            match cep::get_info_by_address(cep::GetInfoByAddressParams {
                federal_unit: p.string("federalUnit")?,
                city: p.string("city")?,
                street: p.string("street")?,
            }) {
                Ok(addresses) => ok(addresses),
                Err(error) => Err(CallError::Threw(error.to_string())),
            }
        }),
        ("cep.getState", |a| {
            ok(cep::get_state(&code(a, 0)?).map(state_json))
        }),
        ("cep.isValid", |a| ok(cep::is_valid(&code(a, 0)?))),
        ("cep.parse", |a| ok(cep::parse(&code(a, 0)?))),
        // certidao
        ("certidao.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = certidao::FormatCertidaoOptions { pad: o.opt("pad")? };
            ok(certidao::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("certidao.getInfo", |a| {
            ok(certidao::get_info(s(a, 0)?).map(|i| {
                json!({
                    "registryCns": i.registry_cns, "acervo": i.acervo, "service": i.service,
                    "year": i.year, "type": i.book_type, "typeCode": i.book_type_code,
                    "book": i.book, "page": i.page, "term": i.term, "checkDigits": i.check_digits,
                })
            }))
        }),
        ("certidao.isValid", |a| {
            let o = Fields::optional(a, 1, &["accept"])?;
            let options = certidao::IsValidCertidaoOptions {
                accept: o.opt("accept")?,
            };
            ok(certidao::is_valid_with_options(s(a, 0)?, Some(options)))
        }),
        ("certidao.parse", |a| ok(certidao::parse(&code(a, 0)?))),
        // cest
        ("cest.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = cest::FormatCestOptions { pad: o.opt("pad")? };
            ok(cest::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("cest.get", |a| {
            ok(cest::get(&code(a, 0)?).map(
                |i| json!({"code": i.code, "description": i.description, "segment": i.segment}),
            ))
        }),
        ("cest.isValid", |a| ok(cest::is_valid(&code(a, 0)?))),
        ("cest.parse", |a| ok(cest::parse(&code(a, 0)?))),
        // cfop
        ("cfop.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = cfop::FormatCfopOptions { pad: o.opt("pad")? };
            ok(cfop::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("cfop.get", |a| {
            ok(cfop::get(&code(a, 0)?).map(|i| entry(i.code, i.description)))
        }),
        ("cfop.isValid", |a| ok(cfop::is_valid(&code(a, 0)?))),
        ("cfop.parse", |a| ok(cfop::parse(&code(a, 0)?))),
        // cid10
        ("cid10.format", |a| ok(cid10::format(s(a, 0)?))),
        ("cid10.get", |a| {
            ok(cid10::get(s(a, 0)?).map(|i| entry(i.code, i.description)))
        }),
        ("cid10.isValid", |a| ok(cid10::is_valid(s(a, 0)?))),
        ("cid10.parse", |a| ok(cid10::parse(s(a, 0)?))),
        // classTrib
        ("classTrib.get", |a| {
            ok(class_trib::get(&code(a, 0)?).map(|i| {
                json!({
                    "code": i.code, "cst": i.cst, "name": i.name, "description": i.description,
                })
            }))
        }),
        ("classTrib.isValid", |a| {
            let o = Fields::optional(a, 1, &["cst"])?;
            ok(class_trib::is_valid(
                &code(a, 0)?,
                o.opt_code("cst")?.as_deref(),
            ))
        }),
        // cnae
        ("cnae.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = cnae::FormatCnaeOptions { pad: o.opt("pad")? };
            ok(cnae::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("cnae.get", |a| {
            ok(cnae::get(&code(a, 0)?).map(|i| entry(i.code, i.description)))
        }),
        ("cnae.isValid", |a| ok(cnae::is_valid(&code(a, 0)?))),
        ("cnae.parse", |a| ok(cnae::parse(&code(a, 0)?))),
        // cnh
        ("cnh.format", |a| {
            let o = Fields::optional(a, 1, &["pad", "obfuscate"])?;
            let options = cnh::FormatCnhOptions {
                pad: o.opt("pad")?,
                obfuscate: o.opt("obfuscate")?,
            };
            ok(cnh::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("cnh.generate", |a| {
            none(a)?;
            ok(cnh::generate())
        }),
        ("cnh.isValid", |a| ok(cnh::is_valid(s(a, 0)?))),
        ("cnh.parse", |a| ok(cnh::parse(&code(a, 0)?))),
        // cno
        ("cno.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = cno::FormatCnoOptions { pad: o.opt("pad")? };
            ok(cno::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("cno.isValid", |a| ok(cno::is_valid(&code(a, 0)?))),
        ("cno.parse", |a| ok(cno::parse(&code(a, 0)?))),
        // cnpj
        ("cnpj.format", |a| {
            let o = Fields::optional(a, 1, &["pad", "version", "obfuscate"])?;
            let options = cnpj::FormatCnpjOptions {
                pad: o.opt("pad")?,
                version: o.opt_int("version")?,
                obfuscate: o.opt("obfuscate")?,
            };
            ok(cnpj::format(&code(a, 0)?, Some(options)))
        }),
        ("cnpj.generate", |a| {
            // The reference takes a bare version or `{ version?, branch? }`.
            let (branch, version) = match a.first() {
                Some(Value::Number(_)) => (None, Some(int(a, 0)?)),
                _ => {
                    let p = Fields::optional(a, 0, &["version", "branch"])?;
                    (p.opt_int("branch")?, p.opt_int("version")?)
                }
            };
            ok(cnpj::generate(branch, version))
        }),
        ("cnpj.getInfo", |a| {
            let o = Fields::optional(a, 1, &["version"])?;
            ok(cnpj::get_info(s(a, 0)?, o.opt_int("version")?).map(|i| {
                json!({
                    "root": i.root, "branch": i.branch, "checkDigits": i.check_digits,
                    "isInitialHeadquarters": i.is_initial_headquarters,
                })
            }))
        }),
        ("cnpj.isValid", |a| {
            let o = Fields::optional(a, 1, &["version"])?;
            ok(cnpj::is_valid(s(a, 0)?, o.opt_int("version")?))
        }),
        ("cnpj.parse", |a| {
            let o = Fields::optional(a, 1, &["version"])?;
            let version = o.opt_int("version")?;
            ok(cnpj::parse_with_version(&code(a, 0)?, version))
        }),
        // cns
        ("cns.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = cns::FormatCnsOptions { pad: o.opt("pad")? };
            ok(cns::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("cns.isValid", |a| ok(cns::is_valid(&code(a, 0)?))),
        ("cns.parse", |a| ok(cns::parse(&code(a, 0)?))),
        // cpf
        ("cpf.format", |a| {
            let o = Fields::optional(a, 1, &["pad", "obfuscate"])?;
            let options = cpf::FormatCpfOptions {
                pad: o.opt("pad")?,
                obfuscate: o.opt("obfuscate")?,
            };
            ok(cpf::format(&code(a, 0)?, Some(options)))
        }),
        ("cpf.generate", |a| {
            ok(match opt_s(a, 0)? {
                Some(state) => cpf::generate_for_state(state),
                None => cpf::generate(),
            })
        }),
        ("cpf.getInfo", |a| {
            ok(cpf::get_info(s(a, 0)?).map(|i| {
                json!({
                    "base": i.base, "fiscalRegion": i.fiscal_region, "states": i.states,
                    "checkDigits": i.check_digits,
                })
            }))
        }),
        ("cpf.isValid", |a| ok(cpf::is_valid(s(a, 0)?))),
        ("cpf.parse", |a| ok(cpf::parse(&code(a, 0)?))),
        // creditCard
        ("creditCard.isValid", |a| {
            ok(credit_card::is_valid(&code(a, 0)?))
        }),
        // csosn
        ("csosn.isValid", |a| ok(csosn::is_valid(&code(a, 0)?))),
        // cst
        ("cst.isValid", |a| {
            let o = Fields::optional(a, 1, &["tax"])?;
            let tax = o.opt_string("tax")?;
            ok(cst::is_valid(
                &code(a, 0)?,
                Some(cst::IsValidCstOptions { tax }),
            ))
        }),
        // cstIbsCbs
        ("cstIbsCbs.get", |a| {
            ok(cst_ibs_cbs::get(&code(a, 0)?).map(|i| entry(i.code, i.description)))
        }),
        ("cstIbsCbs.isValid", |a| {
            ok(cst_ibs_cbs::is_valid(&code(a, 0)?))
        }),
        // currency
        ("currency.convertToWords", |a| {
            ok(currency::convert_to_words(n(a, 0)?))
        }),
        ("currency.format", |a| {
            let o = Fields::optional(a, 1, &["symbol", "precision"])?;
            let options = Some(currency::FormatCurrencyOptions {
                symbol: o.opt("symbol")?,
                precision: o.opt("precision")?,
            });
            ok(match argument(a, 0)? {
                Value::String(text) => currency::format(text.as_str(), options),
                _ => currency::format(n(a, 0)?, options),
            })
        }),
        ("currency.parse", |a| {
            let o = Fields::optional(a, 1, &["precision"])?;
            let options = currency::ParseCurrencyOptions {
                precision: o.opt("precision")?,
            };
            ok(currency::parse_with_options(s(a, 0)?, Some(options)))
        }),
        // date
        ("date.addBusinessDays", |a| {
            let options = business_day_options(a, 2)?;
            ok(date_utils::add_business_days(day(a, 0)?, signed(a, 1)?, options).map(date))
        }),
        ("date.convertToWords", |a| {
            let o = Fields::optional(a, 1, &["style", "weekday"])?;
            let options = date_utils::ConvertDateToWordsOptions {
                style: o.opt_string("style")?,
                weekday: o.opt("weekday")?,
            };
            ok(date_utils::convert_to_words_with_options(
                &date_text(a, 0)?,
                Some(options),
            ))
        }),
        ("date.differenceInBusinessDays", |a| {
            let options = business_day_options(a, 2)?;
            ok(date_utils::difference_in_business_days(
                day(a, 0)?,
                day(a, 1)?,
                options,
            ))
        }),
        ("date.getHolidays", |a| {
            let p = Fields::required(a, 0, &["year", "stateCode"])?;
            let holidays = match p.opt_string("stateCode")? {
                Some(state) => date_utils::get_holidays_by_state(p.year()?, &state),
                None => date_utils::get_holidays(p.year()?),
            };
            list(holidays, holiday_json)
        }),
        ("date.isBusinessDay", |a| {
            let options = business_day_options(a, 1)?;
            ok(date_utils::is_business_day(day(a, 0)?, options))
        }),
        ("date.isHoliday", |a| {
            let p = Fields::optional(a, 0, &["targetDate", "stateCode"])?;
            ok(date_utils::is_holiday(Some(date_utils::IsHolidayParams {
                date: p.opt_date("targetDate")?,
                uf: p.opt_string("stateCode")?,
            })))
        }),
        ("date.subBusinessDays", |a| {
            let options = business_day_options(a, 2)?;
            ok(date_utils::sub_business_days(day(a, 0)?, signed(a, 1)?, options).map(date))
        }),
        // email
        ("email.isValid", |a| ok(email::is_valid(s(a, 0)?))),
        // gtin
        ("gtin.getInfo", |a| {
            ok(gtin::get_info(s(a, 0)?).map(|i| {
                json!({
                    "type": i.gtin_type, "length": i.length, "prefix": i.prefix,
                    "isBrazilian": i.is_brazilian,
                    "isRestrictedCirculation": i.is_restricted_circulation,
                    "checkDigit": i.check_digit,
                })
            }))
        }),
        ("gtin.isValid", |a| {
            let o = Fields::optional(a, 1, &["lengths"])?;
            let lengths: Option<Vec<usize>> = o.opt("lengths")?;
            ok(gtin::is_valid(s(a, 0)?, lengths.as_deref()))
        }),
        // iban
        ("iban.format", |a| ok(iban::format(s(a, 0)?))),
        ("iban.getInfo", |a| {
            ok(iban::get_info(s(a, 0)?).map(|i| {
                json!({
                    "countryCode": i.country_code, "checkDigits": i.check_digits,
                    "bankIspb": i.bank_ispb, "branch": i.branch, "account": i.account,
                    "accountType": i.account_type, "owner": i.owner,
                })
            }))
        }),
        ("iban.isValid", |a| ok(iban::is_valid(s(a, 0)?))),
        ("iban.parse", |a| ok(iban::parse(&code(a, 0)?))),
        // ie
        ("ie.isValid", |a| {
            let p = Fields::required(a, 0, &["value", "stateCode"])?;
            ok(ie::is_valid(&p.string("value")?, &p.string("stateCode")?))
        }),
        // isbn
        ("isbn.format", |a| ok(isbn::format(s(a, 0)?))),
        ("isbn.getInfo", |a| {
            ok(isbn::get_info(s(a, 0)?).map(|i| {
                json!({
                    "isbn": i.isbn, "prefix": i.prefix, "registrationGroup": i.registration_group,
                    "registrant": i.registrant, "publication": i.publication,
                    "checkDigit": i.check_digit, "agency": i.agency,
                    "isBrazilian": i.is_brazilian,
                })
            }))
        }),
        ("isbn.isValid", |a| ok(isbn::is_valid(s(a, 0)?))),
        ("isbn.parse", |a| ok(isbn::parse(s(a, 0)?))),
        // legalNature
        ("legalNature.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = legal_nature::FormatLegalNatureOptions { pad: o.opt("pad")? };
            ok(legal_nature::format_with_options(
                &code(a, 0)?,
                Some(options),
            ))
        }),
        ("legalNature.generate", |a| {
            none(a)?;
            ok(legal_nature::generate())
        }),
        ("legalNature.get", |a| {
            ok(legal_nature::get(&code(a, 0)?).map(legal_nature_json))
        }),
        ("legalNature.getDescription", |a| {
            ok(legal_nature::get_description(s(a, 0)?))
        }),
        ("legalNature.isValid", |a| {
            ok(legal_nature::is_valid(&code(a, 0)?))
        }),
        ("legalNature.list", |a| {
            let o = Fields::optional(a, 0, &["includeLegacy"])?;
            let include_retired = o.opt("includeLegacy")?;
            ok(legal_nature::list_all(Some(
                legal_nature::GetLegalNaturesParams { include_retired },
            )))
        }),
        ("legalNature.listByCategory", |a| {
            let o = Fields::optional(a, 1, &["includeLegacy"])?;
            let include_retired = o.opt("includeLegacy")?;
            let options = legal_nature::GetLegalNaturesByCategoryOptions { include_retired };
            list(
                legal_nature::list_by_category(&code(a, 0)?, Some(options)),
                legal_nature_json,
            )
        }),
        ("legalNature.parse", |a| {
            ok(legal_nature::parse(&code(a, 0)?))
        }),
        // legalProcess
        ("legalProcess.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = legal_process::FormatProcessoJuridicoOptions { pad: o.opt("pad")? };
            ok(legal_process::format(&code(a, 0)?, Some(options)))
        }),
        ("legalProcess.generate", |a| {
            let p = Fields::optional(a, 0, &["year", "court"])?;
            ok(legal_process::generate(Some(
                legal_process::GenerateProcessoJuridicoParams {
                    year: p.opt("year")?,
                    court: p.opt_int("court")?,
                },
            )))
        }),
        ("legalProcess.getInfo", |a| {
            ok(legal_process::get_info(s(a, 0)?).map(|i| {
                json!({
                    "sequentialNumber": i.sequential_number, "checkDigits": i.check_digits,
                    "year": i.year, "segment": i.segment, "segmentCode": i.segment_code,
                    "tribunalCode": i.tribunal_code, "originUnit": i.origin_unit,
                })
            }))
        }),
        ("legalProcess.isValid", |a| {
            ok(legal_process::is_valid(s(a, 0)?))
        }),
        ("legalProcess.parse", |a| {
            ok(legal_process::parse(&code(a, 0)?))
        }),
        // licensePlate
        ("licensePlate.convertToMercosul", |a| {
            ok(license_plate::convert_to_mercosul(s(a, 0)?))
        }),
        ("licensePlate.format", |a| {
            ok(license_plate::format(s(a, 0)?))
        }),
        ("licensePlate.generate", |a| {
            ok(license_plate::generate(opt_s(a, 0)?))
        }),
        ("licensePlate.getFormat", |a| {
            ok(license_plate::get_format(s(a, 0)?))
        }),
        ("licensePlate.isValid", |a| {
            let o = Fields::optional(a, 1, &["format"])?;
            ok(license_plate::is_valid_for_format(
                s(a, 0)?,
                o.opt_string("format")?.as_deref(),
            ))
        }),
        ("licensePlate.parse", |a| ok(license_plate::parse(s(a, 0)?))),
        // municipality
        ("municipality.getByCode", |a| {
            ok(municipality::get_by_code(&code(a, 0)?).map(municipality_json))
        }),
        ("municipality.getCodeByName", |a| {
            let p = Fields::required(a, 0, &["municipalityName", "stateCode"])?;
            ok(municipality::get_code_by_name(
                &p.string("municipalityName")?,
                &p.string("stateCode")?,
            ))
        }),
        ("municipality.list", |a| {
            list(municipality::list(opt_s(a, 0)?), municipality_json)
        }),
        ("municipality.listByAreaCode", |a| {
            list(
                municipality::list_by_area_code(&code(a, 0)?),
                municipality_json,
            )
        }),
        // nbs
        ("nbs.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = nbs::FormatNbsOptions { pad: o.opt("pad")? };
            ok(nbs::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("nbs.get", |a| {
            ok(nbs::get(&code(a, 0)?).map(|i| entry(i.code, i.description)))
        }),
        ("nbs.isValid", |a| ok(nbs::is_valid(&code(a, 0)?))),
        ("nbs.parse", |a| ok(nbs::parse(&code(a, 0)?))),
        // ncm
        ("ncm.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = ncm::FormatNcmOptions { pad: o.opt("pad")? };
            ok(ncm::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("ncm.isValid", |a| ok(ncm::is_valid(&code(a, 0)?))),
        ("ncm.parse", |a| ok(ncm::parse(&code(a, 0)?))),
        // nfeKey
        ("nfeKey.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = nfe_key::FormatNfeKeyOptions { pad: o.opt("pad")? };
            ok(nfe_key::format_with_options(s(a, 0)?, Some(options)))
        }),
        ("nfeKey.getInfo", |a| {
            ok(nfe_key::get_info(s(a, 0)?).map(|i| {
                let site = i.authorization_site;
                let mut info = json!({
                    "stateCode": i.state_code, "year": i.year, "month": i.month, "taxId": i.tax_id,
                    "model": i.model, "series": i.series, "number": i.number,
                    "emissionType": i.emission_type, "code": i.code, "checkDigit": i.check_digit,
                });
                if let Some(site) = site {
                    info["authorizationSite"] = json!(site);
                }
                info
            }))
        }),
        ("nfeKey.isValid", |a| ok(nfe_key::is_valid(s(a, 0)?))),
        ("nfeKey.parse", |a| ok(nfe_key::parse(&code(a, 0)?))),
        // nfseKey
        ("nfseKey.getInfo", |a| {
            ok(nfse_key::get_info(s(a, 0)?).map(|i| {
                json!({
                    "municipalityCode": i.municipality_code, "stateCode": i.state_code,
                    "generatorEnvironment": i.generator_environment, "taxIdType": i.tax_id_type,
                    "taxId": i.tax_id, "number": i.number, "year": i.year, "month": i.month,
                    "code": i.code, "checkDigit": i.check_digit,
                })
            }))
        }),
        ("nfseKey.isValid", |a| ok(nfse_key::is_valid(s(a, 0)?))),
        ("nfseKey.parse", |a| ok(nfse_key::parse(&code(a, 0)?))),
        // number
        ("number.convertToWords", |a| {
            let o = Fields::optional(a, 1, &["gender"])?;
            let feminine = o.opt_string("gender")?.map(|gender| gender == "feminine");
            ok(number::convert_to_words(
                n(a, 0)?,
                Some(number::ConvertNumberToWordsOptions { feminine }),
            ))
        }),
        // passport
        ("passport.format", |a| ok(passport::format(s(a, 0)?))),
        ("passport.generate", |a| {
            none(a)?;
            ok(passport::generate())
        }),
        ("passport.isValid", |a| ok(passport::is_valid(s(a, 0)?))),
        ("passport.parse", |a| ok(passport::parse(s(a, 0)?))),
        // phone
        ("phone.format", |a| {
            let o = Fields::optional(a, 1, &["mask", "obfuscate"])?;
            let options = phone::FormatPhoneOptions {
                mask: o.opt_string("mask")?,
                obfuscate: o.opt("obfuscate")?,
            };
            ok(phone::format(&code(a, 0)?, Some(options)))
        }),
        ("phone.generate", |a| ok(phone::generate(opt_s(a, 0)?))),
        ("phone.isValid", |a| {
            let o = Fields::optional(a, 1, &["version", "accept"])?;
            ok(phone::is_valid(
                s(a, 0)?,
                Some(phone::IsValidPhoneOptions {
                    accept: o.opt("accept")?,
                    version: o.opt_int("version")?,
                }),
            ))
        }),
        ("phone.isValidLandline", |a| {
            ok(phone::is_valid_landline(s(a, 0)?))
        }),
        ("phone.isValidMobile", |a| {
            let o = Fields::optional(a, 1, &["version"])?;
            ok(phone::is_valid_mobile(s(a, 0)?, o.opt_int("version")?))
        }),
        ("phone.isValidService", |a| {
            ok(phone::is_valid_service(s(a, 0)?))
        }),
        ("phone.parse", |a| ok(phone::parse(&code(a, 0)?))),
        ("phone.removeInternationalDialingCode", |a| {
            ok(phone::remove_international_dialing_code(s(a, 0)?))
        }),
        // pis
        ("pis.format", |a| {
            let o = Fields::optional(a, 1, &["pad", "obfuscate"])?;
            let options = pis::FormatPisOptions {
                pad: o.opt("pad")?,
                obfuscate: o.opt("obfuscate")?,
            };
            ok(pis::format(&code(a, 0)?, Some(options)))
        }),
        ("pis.generate", |a| {
            none(a)?;
            ok(pis::generate())
        }),
        ("pis.isValid", |a| ok(pis::is_valid(s(a, 0)?))),
        ("pis.parse", |a| ok(pis::parse(&code(a, 0)?))),
        // pixKey
        ("pixKey.getInfo", |a| {
            ok(pix_key::get_info(s(a, 0)?).map(|i| json!({"type": i.key_type, "value": i.value})))
        }),
        ("pixKey.isValid", |a| {
            let o = Fields::optional(a, 1, &["accept"])?;
            let types = o.opt("accept")?;
            ok(pix_key::is_valid(
                s(a, 0)?,
                Some(pix_key::IsValidPixKeyOptions { types }),
            ))
        }),
        // pixPayload
        ("pixPayload.generate", |a| {
            let p = Fields::required(
                a,
                0,
                &[
                    "key",
                    "url",
                    "merchantName",
                    "merchantCity",
                    "amount",
                    "txid",
                    "description",
                ],
            )?;
            ok(pix_payload::generate(
                pix_payload::GeneratePixPayloadParams {
                    description: p.opt_string("description")?,
                    key: p.opt_string("key")?,
                    url: p.opt_string("url")?,
                    merchant_name: p.string("merchantName")?,
                    merchant_city: p.string("merchantCity")?,
                    amount: p.opt("amount")?,
                    txid: p.opt_string("txid")?,
                },
            ))
        }),
        ("pixPayload.getInfo", |a| {
            ok(pix_payload::get_info(s(a, 0)?).map(|i| {
                json!({
                    "key": i.key, "url": i.url, "merchantName": i.merchant_name,
                    "merchantCity": i.merchant_city, "pointOfInitiation": i.point_of_initiation,
                    "amount": i.amount, "txid": i.txid, "description": i.description,
                    "withdrawalFacilitator": i.withdrawal_facilitator,
                })
            }))
        }),
        ("pixPayload.isValid", |a| {
            ok(pix_payload::is_valid(s(a, 0)?))
        }),
        // registroProfissional
        ("registroProfissional.isValid", |a| {
            let p = Fields::required(a, 0, &["value", "council", "stateCode"])?;
            ok(registro_profissional::is_valid(
                &registro_profissional::IsValidRegistroProfissionalParams {
                    value: p.string("value")?,
                    council: p.string("council")?,
                    state: p.opt_string("stateCode")?,
                },
            ))
        }),
        // renavam
        ("renavam.generate", |a| {
            none(a)?;
            ok(renavam::generate())
        }),
        ("renavam.isValid", |a| ok(renavam::is_valid(&code(a, 0)?))),
        // serviceItem
        ("serviceItem.get", |a| {
            ok(service_item::get(&code(a, 0)?).map(|i| entry(i.code, i.description)))
        }),
        ("serviceItem.isValid", |a| {
            ok(service_item::is_valid(&code(a, 0)?))
        }),
        // state
        ("state.getByIbgeCode", |a| {
            ok(state::get_by_ibge_code_str(&code(a, 0)?).map(state_json))
        }),
        ("state.getCapital", |a| {
            ok(state::get_capital(s(a, 0)?).map(municipality_json))
        }),
        ("state.getCodeByName", |a| {
            ok(state::get_code_by_name(s(a, 0)?))
        }),
        ("state.getNameByCode", |a| {
            ok(state::get_name_by_code(s(a, 0)?))
        }),
        ("state.getRegions", |a| {
            none(a)?;
            list(
                state::get_regions(),
                |i| json!({"code": i.code, "name": i.name, "ibgeCode": i.ibge_code}),
            )
        }),
        ("state.getTimezone", |a| ok(state::get_timezone(s(a, 0)?))),
        ("state.list", |a| {
            none(a)?;
            list(state::list(), state_json)
        }),
        ("state.listByRegion", |a| {
            list(state::list_by_region(s(a, 0)?), state_json)
        }),
        // suframa
        ("suframa.format", |a| {
            let o = Fields::optional(a, 1, &["pad"])?;
            let options = suframa::FormatSuframaOptions { pad: o.opt("pad")? };
            ok(suframa::format_with_options(&code(a, 0)?, Some(options)))
        }),
        ("suframa.generate", |a| {
            none(a)?;
            ok(suframa::generate())
        }),
        ("suframa.isValid", |a| ok(suframa::is_valid(s(a, 0)?))),
        ("suframa.parse", |a| ok(suframa::parse(&code(a, 0)?))),
        // text
        ("text.capitalize", |a| {
            let o = Fields::optional(a, 1, &["lowerCaseWords", "upperCaseWords"])?;
            ok(text::capitalize(
                s(a, 0)?,
                Some(text::CapitalizeOptions {
                    prepositions: o.opt("lowerCaseWords")?,
                    uppercase_words: o.opt("upperCaseWords")?,
                }),
            ))
        }),
        ("text.removeAccents", |a| ok(text::remove_accents(s(a, 0)?))),
        // vin
        ("vin.isValid", |a| {
            let o = Fields::optional(a, 1, &["checkDigit"])?;
            let options = vin::IsValidVinOptions {
                check_digit: o.opt("checkDigit")?,
            };
            ok(vin::is_valid_with_options(s(a, 0)?, Some(options)))
        }),
        // voterId
        ("voterId.format", |a| {
            let o = Fields::optional(a, 1, &["pad", "obfuscate"])?;
            let options = voter_id::FormatVoterIdOptions {
                pad: o.opt("pad")?,
                obfuscate: o.opt("obfuscate")?,
            };
            ok(voter_id::format(&code(a, 0)?, Some(options)))
        }),
        ("voterId.generate", |a| ok(voter_id::generate(opt_s(a, 0)?))),
        ("voterId.getInfo", |a| {
            ok(voter_id::get_info(s(a, 0)?).map(|i| {
                json!({
                    "sequentialNumber": i.sequential_number,
                    "federativeUnion": i.federative_union, "stateCode": i.state_code,
                    "checkDigits": i.check_digits,
                })
            }))
        }),
        ("voterId.isValid", |a| ok(voter_id::is_valid(s(a, 0)?))),
        ("voterId.parse", |a| ok(voter_id::parse(&code(a, 0)?))),
    ];
    let count = entries.len();
    let registry = BTreeMap::from_iter(entries);
    assert_eq!(registry.len(), count, "duplicate registry id");
    registry
}

// Results shared by several functions, with the field names of the contract.

fn bank_json(i: bank::Bank) -> Value {
    json!({"code": i.code, "ispb": i.ispb, "name": i.name})
}

fn entry(code: String, description: String) -> Value {
    json!({"code": code, "description": description})
}

fn state_json(i: state::State) -> Value {
    json!({
        "code": i.code, "name": i.name, "regionCode": i.region_code, "regionName": i.region_name,
        "ibgeCode": i.ibge_code,
    })
}

fn municipality_json(i: municipality::Municipality) -> Value {
    json!({"code": i.code, "name": i.name, "stateCode": i.state_code})
}

fn legal_nature_json(i: legal_nature::LegalNature) -> Value {
    json!({
        "code": i.code, "description": i.description, "legacy": i.legacy,
        "currentCode": i.current_code,
        "category": {"code": i.category.code, "description": i.category.description},
    })
}

fn holiday_json(i: date_utils::Holiday) -> Value {
    json!({"name": i.name, "date": date(i.date), "type": i.holiday_type})
}

/// A date in the ISO form of the contract.
fn date(value: NaiveDate) -> String {
    value.format("%Y-%m-%d").to_string()
}

fn list<T>(items: Vec<T>, to_json: fn(T) -> Value) -> Outcome {
    Ok(Value::Array(items.into_iter().map(to_json).collect()))
}

// Argument and result adapters for the registry.
//
// Rust fixes the type of each argument at compile time, so a case that passes a value of another
// type (`null`, a negative or fractional number where the crate takes `&str`, ...) cannot be
// written as a call. Those are `BadArgs`, and `skip.json` lists them one by one.

/// Argument `i` as a string.
fn s(args: &[Value], i: usize) -> Result<&str, CallError> {
    match argument(args, i)? {
        Value::String(v) => Ok(v),
        other => Err(wrong_type(&format!("argument {i}"), "&str", other)),
    }
}

/// Argument `i` where the contract takes `string | number`. This crate takes `&str`: a caller
/// holding an integer passes `n.to_string()`, and so does the harness.
fn code(args: &[Value], i: usize) -> Result<String, CallError> {
    to_code(argument(args, i)?, &format!("argument {i}"))
}

fn to_code(value: &Value, what: &str) -> Result<String, CallError> {
    const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;
    match value {
        Value::String(v) => Ok(v.clone()),
        Value::Number(v) if v.as_u64().is_some_and(|v| v <= MAX_SAFE_INTEGER) => Ok(v.to_string()),
        other => Err(wrong_type(what, "&str", other)),
    }
}

/// Optional argument `i` as a string (absent or null -> `None`).
fn opt_s(args: &[Value], i: usize) -> Result<Option<&str>, CallError> {
    match args.get(i) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => s(args, i).map(Some),
    }
}

/// Argument `i` as a number.
fn n(args: &[Value], i: usize) -> Result<f64, CallError> {
    let value = argument(args, i)?;
    value
        .as_f64()
        .ok_or_else(|| wrong_type(&format!("argument {i}"), "f64", value))
}

/// Argument `i` as an unsigned integer.
fn int<T: TryFrom<u64>>(args: &[Value], i: usize) -> Result<T, CallError> {
    to_int(argument(args, i)?, &format!("argument {i}"))
}

fn to_int<T: TryFrom<u64>>(value: &Value, what: &str) -> Result<T, CallError> {
    value
        .as_u64()
        .and_then(|v| T::try_from(v).ok())
        .ok_or_else(|| wrong_type(what, "an unsigned integer", value))
}

/// Argument `i` as a signed integer.
fn signed(args: &[Value], i: usize) -> Result<i64, CallError> {
    let value = argument(args, i)?;
    value
        .as_i64()
        .ok_or_else(|| wrong_type(&format!("argument {i}"), "i64", value))
}

/// Argument `i` as a date (`yyyy-mm-dd`).
fn day(args: &[Value], i: usize) -> Result<NaiveDate, CallError> {
    to_date(argument(args, i)?, &format!("argument {i}"))
}

/// A date argument: `{"$date": "2024-01-02"}`. A date in text is not a date.
fn to_date(value: &Value, what: &str) -> Result<NaiveDate, CallError> {
    value
        .get("$date")
        .and_then(Value::as_str)
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| wrong_type(what, "NaiveDate", value))
}

/// A date in text, or a date value in the text of `NaiveDate::to_string`.
fn date_text(args: &[Value], i: usize) -> Result<String, CallError> {
    match argument(args, i)?.get("$date") {
        Some(_) => day(args, i).map(date),
        None => s(args, i).map(str::to_string),
    }
}

fn business_day_options(
    args: &[Value],
    i: usize,
) -> Result<Option<date_utils::BusinessDayOptions>, CallError> {
    let o = Fields::optional(
        args,
        i,
        &["stateCode", "includeOptional", "includeSaturday"],
    )?;
    Ok(Some(date_utils::BusinessDayOptions {
        include_optional: o.opt("includeOptional")?,
        uf: o.opt_string("stateCode")?,
        include_saturday: o.opt("includeSaturday")?,
    }))
}

/// The function takes no arguments (or none of the contract's optional ones is supported).
fn none(args: &[Value]) -> Result<(), CallError> {
    if args.is_empty() {
        Ok(())
    } else {
        Err(bad(format!(
            "this lib takes no arguments, got {}",
            args.len()
        )))
    }
}

thread_local! {
    /// One bit per argument the running adapter has read (see `call`).
    static READ: Cell<u32> = const { Cell::new(0) };
}

fn mark_read(i: usize) {
    READ.with(|read| read.set(read.get() | 1 << i));
}

/// Required argument `i`.
fn argument(args: &[Value], i: usize) -> Result<&Value, CallError> {
    mark_read(i);
    args.get(i)
        .ok_or_else(|| bad(format!("missing argument {i}")))
}

/// An options or parameters object, and the keys this lib supports.
struct Fields<'a>(Option<&'a Map<String, Value>>);

impl<'a> Fields<'a> {
    /// Argument `i`, absent or null -> no options.
    fn optional(args: &'a [Value], i: usize, known: &[&str]) -> Result<Self, CallError> {
        mark_read(i);
        match args.get(i) {
            None | Some(Value::Null) => Ok(Fields(None)),
            Some(_) => Self::required(args, i, known),
        }
    }

    fn required(args: &'a [Value], i: usize, known: &[&str]) -> Result<Self, CallError> {
        let value = argument(args, i)?;
        let Value::Object(map) = value else {
            return Err(wrong_type(&format!("argument {i}"), "a struct", value));
        };
        match map.keys().find(|key| !known.contains(&key.as_str())) {
            Some(key) => Err(bad(format!("this lib has no option `{key}`"))),
            None => Ok(Fields(Some(map))),
        }
    }

    fn get(&self, key: &str) -> Option<&'a Value> {
        self.0.and_then(|map| map.get(key))
    }

    /// A required field.
    fn string(&self, key: &str) -> Result<String, CallError> {
        self.opt_string(key)?
            .ok_or_else(|| bad(format!("Rust requires `{key}`, the case leaves it out")))
    }

    /// `null` is not the same as an absent field in the contract, but Rust only has `None`.
    fn opt_with<T>(
        &self,
        key: &str,
        read: impl Fn(&Value, &str) -> Result<T, CallError>,
    ) -> Result<Option<T>, CallError> {
        self.get(key)
            .map(|value| read(value, &format!("`{key}`")))
            .transpose()
    }

    fn opt<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>, CallError> {
        self.opt_with(key, |value, what| {
            serde_json::from_value(value.clone())
                .map_err(|_| wrong_type(what, std::any::type_name::<T>(), value))
        })
    }

    fn opt_string(&self, key: &str) -> Result<Option<String>, CallError> {
        self.opt(key)
    }

    fn opt_code(&self, key: &str) -> Result<Option<String>, CallError> {
        self.opt_with(key, to_code)
    }

    fn opt_int<T: TryFrom<u64>>(&self, key: &str) -> Result<Option<T>, CallError> {
        self.opt_with(key, to_int)
    }

    fn opt_date(&self, key: &str) -> Result<Option<NaiveDate>, CallError> {
        self.opt_with(key, to_date)
    }

    fn year(&self) -> Result<i32, CallError> {
        self.opt("year")?
            .ok_or_else(|| bad("Rust requires `year`, the case leaves it out".into()))
    }
}

fn bad(message: String) -> CallError {
    CallError::BadArgs(message)
}

fn wrong_type(what: &str, expected: &str, value: &Value) -> CallError {
    bad(format!(
        "{what} is {expected} in Rust, the case passes {value}"
    ))
}

/// The result in JSON form (`Option::None` -> `null`, maps -> objects).
fn ok<T: serde::Serialize>(value: T) -> Outcome {
    serde_json::to_value(value).map_err(|e| CallError::Threw(format!("not serializable: {e}")))
}

// ---------------------------------------------------------------------------------------------
// Comparison (cases/index.json -> comparison; self-tested against cases/equality.json).
// ---------------------------------------------------------------------------------------------

/// Object key as compared: lowercased, only a-z and 0-9 (`zipCode` == `zip_code`).
fn flat_key(key: &str) -> String {
    key.chars()
        .flat_map(char::to_lowercase)
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

fn values_equal(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Null, _) => actual.is_null(),
        (Value::Number(e), Value::Number(a)) => {
            let (e, a) = (
                e.as_f64().unwrap_or(f64::NAN),
                a.as_f64().unwrap_or(f64::NAN),
            );
            (e - a).abs() <= 1e-9 * e.abs().max(1.0)
        }
        (Value::Array(e), Value::Array(a)) => {
            e.len() == a.len() && e.iter().zip(a).all(|(e, a)| values_equal(e, a))
        }
        (Value::Object(e), Value::Object(a)) => {
            let flat = |o: &Map<String, Value>| -> BTreeMap<String, Value> {
                o.iter().map(|(k, v)| (flat_key(k), v.clone())).collect()
            };
            let (e, a) = (flat(e), flat(a));
            e.keys().chain(a.keys()).all(|k| {
                values_equal(
                    e.get(k).unwrap_or(&Value::Null),
                    a.get(k).unwrap_or(&Value::Null),
                )
            })
        }
        (Value::Bool(e), Value::Bool(a)) => e == a,
        (Value::String(e), Value::String(a)) => e == a,
        _ => false,
    }
}

// ---------------------------------------------------------------------------------------------
// The suite.
// ---------------------------------------------------------------------------------------------

/// `api-contract/` at the crate root (or `$API_CONTRACT_DIR`), whatever the working directory.
fn contract_dir() -> PathBuf {
    std::env::var_os("API_CONTRACT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("api-contract"))
}

fn read_json(path: &Path) -> Value {
    let text =
        fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", path.display()))
}

fn field<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.get(key).unwrap_or(&Value::Null)
}

/// One native test.
struct Test {
    name: String,
    run: Box<dyn Fn() -> Status>,
}

enum Status {
    Pass,
    Fail(String),
    Skip(String),
}

/// Every test of the suite: registry self-checks, the equality self-test, then one per case.
fn collect_tests() -> Vec<Test> {
    let dir = contract_dir();
    let registry = registry();
    let network = std::env::var("API_CONTRACT_NETWORK").is_ok_and(|v| v == "1");
    let no_skip = std::env::var("API_CONTRACT_NO_SKIP").is_ok_and(|v| v == "1");
    let skips: BTreeMap<String, String> = match read_json(&dir.join("skip.json")) {
        Value::Object(map) => map
            .into_iter()
            .map(|(id, why)| (id, why.as_str().unwrap_or("skip.json").to_owned()))
            .collect(),
        _ => BTreeMap::new(),
    };

    let mut domain_files: Vec<PathBuf> = fs::read_dir(dir.join("cases"))
        .unwrap_or_else(|e| panic!("cannot list {}/cases: {e}", dir.display()))
        .map(|entry| entry.expect("readable directory entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter(|p| !p.ends_with("index.json") && !p.ends_with("equality.json"))
        .collect();
    domain_files.sort();
    // More answers of the JavaScript library for dates, states and banks.
    domain_files.extend(Some(dir.join("javascript/cases.json")).filter(|p| p.exists()));
    let functions: Vec<Value> = domain_files
        .iter()
        .flat_map(
            |p| match read_json(p).get_mut("functions").map(Value::take) {
                Some(Value::Array(fns)) => fns,
                _ => panic!("{}: no `functions` array", p.display()),
            },
        )
        .collect();

    let mut tests = Vec::new();

    // Registry entries unknown to the suite fail (a typo, or a renamed contract function).
    let known: Vec<&str> = functions.iter().filter_map(|f| f["id"].as_str()).collect();
    let unknown: Vec<String> = registry
        .keys()
        .filter(|id| !known.contains(id))
        .map(|id| id.to_string())
        .collect();
    tests.push(Test {
        name: "registry::ids_are_contract_functions".into(),
        run: Box::new(move || match unknown.is_empty() {
            true => Status::Pass,
            false => Status::Fail(format!("not in the suite: {}", unknown.join(", "))),
        }),
    });

    // An entry of skip.json that names no case is a typo, or a case that has a new name.
    let cases: BTreeSet<&str> = functions
        .iter()
        .filter_map(|f| f["cases"].as_array())
        .flatten()
        .filter_map(|case| field(case, "id").as_str())
        .collect();
    let stale: Vec<String> = skips
        .keys()
        .filter(|id| !cases.contains(id.as_str()))
        .cloned()
        .collect();
    tests.push(Test {
        name: "skip_json::ids_are_cases".into(),
        run: Box::new(move || match stale.is_empty() {
            true => Status::Pass,
            false => Status::Fail(format!("not in the suite: {}", stale.join(", "))),
        }),
    });

    // The comparison function judges every pair of cases/equality.json like every other lib.
    if let Value::Array(pairs) = read_json(&dir.join("cases").join("equality.json")) {
        for (i, pair) in pairs.into_iter().enumerate() {
            tests.push(Test {
                name: format!(
                    "equality#{i} ({})",
                    field(&pair, "why").as_str().unwrap_or("")
                ),
                run: Box::new(move || {
                    let (expected, actual) = (field(&pair, "expected"), field(&pair, "actual"));
                    let want = field(&pair, "equal").as_bool().unwrap_or(true);
                    match values_equal(expected, actual) == want {
                        true => Status::Pass,
                        false => Status::Fail(format!(
                            "values_equal({expected}, {actual}) should be {want}"
                        )),
                    }
                }),
            });
        }
    }

    for function in functions {
        let id = field(&function, "id")
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let adapter = registry.get(id.as_str()).copied();
        let offline = !field(&function, "network").as_bool().unwrap_or(false) || network;
        let Value::Array(cases) = function["cases"].clone() else {
            continue;
        };
        for case in cases {
            let name = field(&case, "id").as_str().unwrap_or(&id).to_owned();
            let listed = skips.get(&name).filter(|_| !no_skip);
            let skip = match (&adapter, listed) {
                (None, _) => Some("not implemented".to_owned()),
                _ if !offline => Some("network function (set API_CONTRACT_NETWORK=1)".to_owned()),
                (_, Some(why)) => Some(format!("skip.json: {why}")),
                _ => None,
            };
            let registry = registry.clone();
            tests.push(Test {
                name,
                run: Box::new(move || match (&skip, adapter) {
                    (Some(why), _) => Status::Skip(why.clone()),
                    (None, Some(adapter)) => run_case(&case, adapter, &registry),
                    (None, None) => unreachable!(),
                }),
            });
        }
    }
    tests
}

/// Call the lib, turning a panic into `Threw` (a panicking function "throws").
///
/// An argument the adapter did not read is one this lib does not take: `BadArgs`, so that an
/// unsupported option never passes unnoticed.
fn call(adapter: Adapter, args: &[Value]) -> Outcome {
    READ.with(|read| read.set(0));
    let outcome =
        panic::catch_unwind(AssertUnwindSafe(|| adapter(args))).unwrap_or_else(|payload| {
            let message = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            Err(CallError::Threw(format!("panicked: {message}")))
        });
    match (0..args.len()).find(|i| READ.with(Cell::get) & (1 << i) == 0) {
        Some(i) if !matches!(outcome, Err(CallError::BadArgs(_))) => {
            Err(bad(format!("this lib has no argument {i}: {}", args[i])))
        }
        _ => outcome,
    }
}

fn run_case(case: &Value, adapter: Adapter, registry: &BTreeMap<&str, Adapter>) -> Status {
    let args = match &case["args"] {
        Value::Array(args) => args.clone(),
        _ => Vec::new(),
    };
    let expect = field(case, "expect");
    if let Some(target) = expect.get("satisfies").and_then(Value::as_str) {
        if !registry.contains_key(target) {
            return Status::Skip(format!("{target} is not implemented by this lib"));
        }
    }
    let repeat = case.get("repeat").and_then(Value::as_u64).unwrap_or(1);
    for _ in 0..repeat {
        let outcome = call(adapter, &args);
        if let Err(CallError::BadArgs(why)) = &outcome {
            return Status::Fail(format!(
                "arguments {case_args} not supported: {why}",
                case_args = case["args"]
            ));
        }
        if let Err(message) = check(expect, outcome, registry) {
            return Status::Fail(message);
        }
    }
    Status::Pass
}

/// The expectation of a case (exactly one of `returns`, `throws`, `matches`, `satisfies`).
fn check(
    expect: &Value,
    outcome: Outcome,
    registry: &BTreeMap<&str, Adapter>,
) -> Result<(), String> {
    let shown = |o: &Outcome| match o {
        Ok(v) => v.to_string(),
        Err(e) => e.to_string(),
    };
    if let Some(want) = expect.get("returns") {
        return match &outcome {
            Ok(got) if values_equal(want, got) => Ok(()),
            _ => Err(format!("expected {want}, got {}", shown(&outcome))),
        };
    }
    if expect.get("throws").is_some() {
        return match outcome {
            Err(CallError::Threw(_)) => Ok(()),
            _ => Err(format!("expected an error, got {}", shown(&outcome))),
        };
    }
    if let Some(pattern) = expect.get("matches").and_then(Value::as_str) {
        let re = regex::Regex::new(pattern).map_err(|e| format!("bad pattern /{pattern}/: {e}"))?;
        return match &outcome {
            Ok(Value::String(got)) if re.is_match(got) => Ok(()),
            _ => Err(format!("expected /{pattern}/, got {}", shown(&outcome))),
        };
    }
    if let Some(target) = expect.get("satisfies").and_then(Value::as_str) {
        let value =
            outcome.map_err(|e| format!("expected a value satisfying {target}, got {e}"))?;
        return match call(registry[target], std::slice::from_ref(&value)) {
            Ok(Value::Bool(true)) => Ok(()),
            other => Err(format!(
                "{value} does not satisfy {target} (got {})",
                shown(&other)
            )),
        };
    }
    Err(format!("unknown expectation {expect}"))
}

// ---------------------------------------------------------------------------------------------
// A minimal libtest look-alike.
// ---------------------------------------------------------------------------------------------

fn main() -> ExitCode {
    let mut filters = Vec::new();
    let mut skip_filters = Vec::new();
    let (mut exact, mut list) = (false, false);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--exact" => exact = true,
            "--list" => list = true,
            "--skip" => skip_filters.extend(args.next()),
            // libtest options taking a value, accepted and ignored.
            "--test-threads" | "--color" | "--format" | "--logfile" | "-Z" => {
                args.next();
            }
            a if a.starts_with('-') => {} // --nocapture, --quiet, --ignored, ...: not meaningful here
            _ => filters.push(arg),
        }
    }
    let matches = |name: &str, f: &String| {
        if exact {
            name == f
        } else {
            name.contains(f.as_str())
        }
    };
    let all = collect_tests();
    let total = all.len();
    let selected: Vec<Test> = all
        .into_iter()
        .filter(|t| filters.is_empty() || filters.iter().any(|f| matches(&t.name, f)))
        .filter(|t| !skip_filters.iter().any(|f| matches(&t.name, f)))
        .collect();
    let filtered_out = total - selected.len();

    if list {
        for t in &selected {
            println!("{}: test", t.name);
        }
        return ExitCode::SUCCESS;
    }

    println!("\nrunning {} tests", selected.len());
    // Silence the default panic message: a panic is reported as the case's result.
    let hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let (mut passed, mut ignored, mut failures) = (0, 0, Vec::new());
    for t in &selected {
        match (t.run)() {
            Status::Pass => {
                passed += 1;
                println!("test {} ... ok", t.name);
            }
            Status::Skip(why) => {
                ignored += 1;
                println!("test {} ... ignored, {why}", t.name);
            }
            Status::Fail(why) => {
                println!("test {} ... FAILED", t.name);
                failures.push((t.name.as_str(), why));
            }
        }
    }
    panic::set_hook(hook);

    if !failures.is_empty() {
        println!("\nfailures:\n");
        for (name, why) in &failures {
            println!("---- {name} ----\n{why}\n");
        }
        println!("failures:");
        for (name, _) in &failures {
            println!("    {name}");
        }
    }
    let verdict = if failures.is_empty() { "ok" } else { "FAILED" };
    println!(
        "\ntest result: {verdict}. {passed} passed; {} failed; {ignored} ignored; 0 measured; {filtered_out} filtered out\n",
        failures.len()
    );
    if failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
