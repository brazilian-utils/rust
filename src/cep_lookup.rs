//! The address lookups of [`crate::cep`], over HTTP.

use crate::{cep, mask, state};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// The address of a CEP, as returned by [`get_address_info`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddressInfo {
    /// The CEP, as 8 digits without the mask.
    pub cep: String,
    /// The two-letter code of the state (UF).
    pub state: String,
    pub city: String,
    /// Empty when the CEP covers a whole city.
    pub neighborhood: String,
    /// Empty when the CEP covers a whole city.
    pub street: String,
}

/// Options for [`get_address_info`].
#[derive(Debug, Clone, Default)]
pub struct GetAddressInfoOptions {
    /// The services to ask: `"viacep"`, `"brasilapi"` and `"widenet"`. Any other name is
    /// ignored. Defaults to ViaCEP and BrasilAPI. Widenet is usually unavailable, and is
    /// only there for compatibility.
    pub providers: Option<Vec<String>>,
    /// The time limit of the whole lookup, in milliseconds. Defaults to no limit.
    pub timeout_ms: Option<u64>,
}

/// Why [`get_address_info`] has no address.
#[derive(Debug, Clone, PartialEq)]
pub enum GetAddressInfoError {
    /// The CEP or an option is not valid. No request was made.
    Validation(String),
    /// No service knows the CEP.
    NotFound(String),
    /// The services did not answer, or did not answer in time.
    Service(String),
}

impl fmt::Display for GetAddressInfoError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Validation(message) | Self::NotFound(message) | Self::Service(message) => {
                write!(f, "{}", message)
            }
        }
    }
}

impl Error for GetAddressInfoError {}

/// An address of ViaCEP, under the names of its fields, as returned by
/// [`get_info_by_address`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CepAddressInfo {
    /// The CEP, with the mask `00000-000`.
    pub cep: String,
    pub logradouro: String,
    pub complemento: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unidade: Option<String>,
    pub bairro: String,
    pub localidade: String,
    pub uf: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estado: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regiao: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ibge: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gia: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ddd: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub siafi: Option<String>,
    /// The fields that ViaCEP adds later.
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// Parameters for [`get_info_by_address`].
#[derive(Debug, Clone, Default)]
pub struct GetInfoByAddressParams {
    /// The two-letter code of the state (UF), ignoring case and surrounding whitespace.
    pub federal_unit: String,
    /// The name of the city, with at least 3 characters.
    pub city: String,
    /// The name of the street, or part of it, with at least 3 characters.
    pub street: String,
}

/// Why [`get_info_by_address`] has no address.
#[derive(Debug)]
pub enum GetInfoByAddressError {
    /// A parameter is not valid. No request was made.
    Validation(String),
    /// ViaCEP has no address for the parameters.
    NotFound(String),
    /// ViaCEP answered with an HTTP error status.
    Status(u16),
    /// The request failed, or the answer cannot be read.
    Request(Box<dyn Error + Send + Sync>),
}

impl fmt::Display for GetInfoByAddressError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Validation(message) | Self::NotFound(message) => write!(f, "{}", message),
            Self::Status(status) => write!(f, "ViaCEP request failed with status {}", status),
            Self::Request(error) => write!(f, "{}", error),
        }
    }
}

impl Error for GetInfoByAddressError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Request(error) => Some(error.as_ref()),
            _ => None,
        }
    }
}

/// Fetches the address of a CEP from more than one service at the same time (network
/// call), and returns the first good answer.
///
/// Every character of `cep` that is not a digit is ignored; 8 digits must be left. An
/// answer only counts when its CEP is the one asked for and its state is the one that
/// owns the CEP. Network failures are tried again, up to 2 times for each service.
///
/// Unlike [`get_address_from_cep`](crate::cep::get_address_from_cep), a service that is
/// down is not a CEP that does not exist: each one has its own error.
///
/// # Examples
///
/// ```no_run
/// use brazilian_utils::cep::{get_address_info, GetAddressInfoError, GetAddressInfoOptions};
///
/// let options = GetAddressInfoOptions {
///     timeout_ms: Some(5_000),
///     ..Default::default()
/// };
/// match get_address_info("01310-100", Some(options)) {
///     Ok(address) => println!("{}, {}", address.street, address.city),
///     Err(GetAddressInfoError::NotFound(_)) => println!("no such CEP"),
///     Err(error) => println!("try again later: {}", error),
/// }
/// ```
pub fn get_address_info(
    cep: &str,
    options: Option<GetAddressInfoOptions>,
) -> Result<AddressInfo, GetAddressInfoError> {
    fetch_address_info(cep, options, Arc::new(fetch))
}

/// Looks up the CEPs of a street in ViaCEP (network call), up to the 50 addresses that
/// the service returns.
///
/// The accents and the surrounding whitespace of the city and of the street are removed.
/// Network failures are tried again, up to 2 times.
///
/// # Examples
///
/// ```no_run
/// use brazilian_utils::cep::{get_info_by_address, GetInfoByAddressParams};
///
/// let addresses = get_info_by_address(GetInfoByAddressParams {
///     federal_unit: "SP".to_string(),
///     city: "São Paulo".to_string(),
///     street: "Avenida Paulista".to_string(),
/// })?;
/// println!("{}: {}", addresses[0].cep, addresses[0].complemento);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn get_info_by_address(
    params: GetInfoByAddressParams,
) -> Result<Vec<CepAddressInfo>, GetInfoByAddressError> {
    fetch_info_by_address(params, &fetch)
}

/// What a service answered.
struct Response {
    status: u16,
    body: Vec<u8>,
}

struct FetchError {
    /// Whether the request itself failed, and not the reading of the answer.
    can_retry: bool,
    source: Box<dyn Error + Send + Sync>,
}

/// How the lookups make a request. The tests give their own.
type Fetch = dyn Fn(&str, Option<Instant>) -> Result<Response, FetchError> + Send + Sync;

fn fetch(url: &str, deadline: Option<Instant>) -> Result<Response, FetchError> {
    let request = || {
        // Without a limit of its own, `reqwest` stops after 30 seconds.
        let timeout = deadline.map(|d| d.saturating_duration_since(Instant::now()));
        reqwest::blocking::Client::builder()
            .timeout(timeout)
            .build()?
            .get(url)
            .send()
    };
    let response = request().map_err(|error| FetchError {
        can_retry: true,
        source: error.into(),
    })?;
    let status = response.status().as_u16();
    let body = response.bytes().map_err(|error| FetchError {
        can_retry: false,
        source: error.into(),
    })?;
    Ok(Response {
        status,
        body: body.to_vec(),
    })
}

const RETRIES: u32 = 2;
const RETRY_DELAY: Duration = Duration::from_millis(250);

/// Fetches, and tries again when the network fails before the deadline.
fn fetch_with_retry(
    fetch: &Fetch,
    url: &str,
    deadline: Option<Instant>,
) -> Result<Response, Box<dyn Error + Send + Sync>> {
    let mut attempt = 0;
    loop {
        let error = match fetch(url, deadline) {
            Ok(response) => return Ok(response),
            Err(error) => error,
        };
        attempt += 1;
        let delay = RETRY_DELAY * attempt;
        let is_late = deadline.is_some_and(|deadline| Instant::now() + delay >= deadline);
        if !error.can_retry || attempt > RETRIES || is_late {
            return Err(error.source);
        }
        thread::sleep(delay);
    }
}

fn is_success(status: u16) -> bool {
    (200..300).contains(&status)
}

/// A service that knows the addresses of the CEPs.
#[derive(Clone, Copy)]
enum Provider {
    ViaCep,
    BrasilApi,
    Widenet,
}

impl Provider {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "viacep" => Some(Self::ViaCep),
            "brasilapi" => Some(Self::BrasilApi),
            "widenet" => Some(Self::Widenet),
            _ => None,
        }
    }

    fn url(self, cep: &str) -> String {
        match self {
            Self::ViaCep => format!("https://viacep.com.br/ws/{}/json/", cep),
            Self::BrasilApi => format!("https://brasilapi.com.br/api/cep/v1/{}", cep),
            Self::Widenet => format!("https://apps.widenet.com.br/busca-cep/api/cep/{}.json", cep),
        }
    }

    /// The names of the fields: CEP, state, city, neighborhood and street.
    fn fields(self) -> [&'static str; 5] {
        match self {
            Self::ViaCep => ["cep", "uf", "localidade", "bairro", "logradouro"],
            Self::BrasilApi => ["cep", "state", "city", "neighborhood", "street"],
            Self::Widenet => ["code", "state", "city", "district", "address"],
        }
    }

    /// Whether the answer says that the CEP does not exist.
    fn is_not_found(self, record: &Value) -> bool {
        match self {
            Self::ViaCep => is_set(&record["erro"]),
            Self::BrasilApi => is_set(&record["errors"]),
            Self::Widenet => record["status"] != 200 || record["ok"] != true,
        }
    }

    fn fetch_address(
        self,
        fetch: &Fetch,
        cep: &str,
        deadline: Option<Instant>,
    ) -> Result<AddressInfo, Failure> {
        let response =
            fetch_with_retry(fetch, &self.url(cep), deadline).map_err(|_| Failure::Service)?;
        if matches!(self, Self::BrasilApi) && response.status == 404 {
            return Err(Failure::MaybeNotFound);
        }
        if !is_success(response.status) {
            return Err(Failure::Service);
        }

        let record: Value = serde_json::from_slice(&response.body).map_err(|_| Failure::Service)?;
        let [found_cep, state, city, neighborhood, street] = self
            .fields()
            .map(|name| record[name].as_str().unwrap_or_default().to_string());
        let address = AddressInfo {
            cep: format!("{:0>8}", mask::only_digits(&found_cep)),
            state,
            city,
            neighborhood,
            street,
        };
        if self.is_not_found(&record) || found_cep.is_empty() || !is_address_of(&address, cep) {
            return Err(Failure::NotFound);
        }
        Ok(address)
    }
}

/// Why a service gave no address.
enum Failure {
    NotFound,
    /// BrasilAPI answers 404 for a CEP that does not exist and also when the services
    /// that it asks are down.
    MaybeNotFound,
    Service,
}

/// Whether a flag of an answer is on, however the service writes it.
fn is_set(flag: &Value) -> bool {
    !matches!(flag, Value::Null | Value::Bool(false)) && *flag != 0 && *flag != ""
}

/// Whether the address is the one of the CEP: a service may answer with another one.
fn is_address_of(address: &AddressInfo, cep: &str) -> bool {
    let is_same_state = match cep::get_state(cep) {
        Some(state) => address.state.is_empty() || address.state.to_uppercase() == state.code,
        None => true,
    };
    address.cep == cep && is_same_state
}

fn fetch_address_info(
    cep: &str,
    options: Option<GetAddressInfoOptions>,
    fetch: Arc<Fetch>,
) -> Result<AddressInfo, GetAddressInfoError> {
    let options = options.unwrap_or_default();
    let cep = mask::only_digits(cep);
    if cep.len() != 8 {
        return Err(GetAddressInfoError::Validation("CEP inválido".to_string()));
    }
    let providers: Vec<Provider> = match &options.providers {
        Some(names) => names
            .iter()
            .filter_map(|n| Provider::from_name(n))
            .collect(),
        None => vec![Provider::ViaCep, Provider::BrasilApi],
    };
    if providers.is_empty() {
        return Err(GetAddressInfoError::Validation(
            "Nenhum provedor válido especificado".to_string(),
        ));
    }
    if options.timeout_ms == Some(0) {
        return Err(GetAddressInfoError::Validation(
            "Tempo limite inválido".to_string(),
        ));
    }
    // A limit too far to be a date is no limit.
    let deadline = options
        .timeout_ms
        .and_then(|ms| Instant::now().checked_add(Duration::from_millis(ms)));

    let (sender, answers) = mpsc::channel();
    for provider in providers {
        let (sender, fetch, cep) = (sender.clone(), Arc::clone(&fetch), cep.clone());
        // A request that lost the race ends by itself, and nobody reads its answer.
        thread::spawn(move || sender.send(provider.fetch_address(&*fetch, &cep, deadline)));
    }
    drop(sender);

    let mut is_not_found = false;
    let mut has_service_failed = false;
    loop {
        let answer = match deadline {
            Some(deadline) => {
                answers.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            }
            None => answers.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match answer {
            Ok(Ok(address)) => return Ok(address),
            Ok(Err(Failure::NotFound)) => is_not_found = true,
            Ok(Err(Failure::MaybeNotFound)) => {}
            Ok(Err(Failure::Service)) => has_service_failed = true,
            Err(RecvTimeoutError::Timeout) => {
                has_service_failed = true;
                break;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    if is_not_found || !has_service_failed {
        Err(GetAddressInfoError::NotFound(
            "CEP não encontrado em nenhum serviço".to_string(),
        ))
    } else {
        Err(GetAddressInfoError::Service(
            "Todos os serviços estão fora de serviço ou indisponíveis".to_string(),
        ))
    }
}

fn fetch_info_by_address(
    params: GetInfoByAddressParams,
    fetch: &Fetch,
) -> Result<Vec<CepAddressInfo>, GetInfoByAddressError> {
    let GetInfoByAddressParams {
        federal_unit,
        city,
        street,
    } = params;

    let state_code = mask::trim(&federal_unit).to_uppercase();
    if state::get_name_by_code(&state_code).is_none() {
        return Err(GetInfoByAddressError::Validation(format!(
            "Invalid UF: {}",
            federal_unit
        )));
    }
    let (city_part, street_part) = match (read_address_part(&city), read_address_part(&street)) {
        (Some(city), Some(street)) => (city, street),
        _ => {
            return Err(GetInfoByAddressError::Validation(
                "City and street are required, with at least 3 characters each".to_string(),
            ))
        }
    };

    let url = format!(
        "https://viacep.com.br/ws/{}/{}/{}/json/",
        state_code,
        encode_uri_component(&city_part),
        encode_uri_component(&street_part)
    );
    let response = fetch_with_retry(fetch, &url, None).map_err(GetInfoByAddressError::Request)?;
    if !is_success(response.status) {
        return Err(GetInfoByAddressError::Status(response.status));
    }

    let answer: Value = serde_json::from_slice(&response.body)
        .map_err(|error| GetInfoByAddressError::Request(error.into()))?;
    if !answer.as_array().is_some_and(|list| !list.is_empty()) {
        return Err(GetInfoByAddressError::NotFound(format!(
            "{} - {} - {}",
            state_code, city, street
        )));
    }
    serde_json::from_value(answer).map_err(|error| GetInfoByAddressError::Request(error.into()))
}

/// Removes the accents and the surrounding whitespace. ViaCEP takes at least 3
/// characters.
fn read_address_part(value: &str) -> Option<String> {
    let value = crate::text::remove_accents(value);
    let value = mask::trim(&value);
    (value.encode_utf16().count() >= 3).then(|| value.to_string())
}

/// Encodes a text as one segment of the path of a URL.
fn encode_uri_component(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' => char::from(byte).to_string(),
            b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                char::from(byte).to_string()
            }
            _ => format!("%{:02X}", byte),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// What the fake network does with each request, by a part of the URL.
    enum Answer {
        Status(u16, &'static str),
        NetworkError,
        /// Answers after a while.
        Late(u64, &'static str),
    }
    use Answer::{Late, NetworkError, Status};

    const VIACEP: &str = r#"{"cep":"01310-100","logradouro":"Avenida Paulista","complemento":"de 612 a 1510 - lado par","unidade":"","bairro":"Bela Vista","localidade":"São Paulo","uf":"SP","estado":"São Paulo","ibge":"3550308","ddd":"11"}"#;
    const BRASIL_API: &str = r#"{"cep":"1310100","state":"SP","city":"São Paulo","neighborhood":"Bela Vista","street":"Avenida Paulista","service":"open-cep"}"#;

    type Requests = Arc<Mutex<Vec<String>>>;

    fn network(answers: Vec<(&'static str, Answer)>) -> (Arc<Fetch>, Requests) {
        let requests = Requests::default();
        let log = Arc::clone(&requests);
        let fetch = move |url: &str, _: Option<Instant>| {
            log.lock().unwrap().push(url.to_string());
            let (_, answer) = answers
                .iter()
                .find(|(part, _)| url.contains(part))
                .expect("a request to a service that the test does not expect");
            let respond = |status, body: &str| {
                Ok(Response {
                    status,
                    body: body.as_bytes().to_vec(),
                })
            };
            match answer {
                Status(status, body) => respond(*status, body),
                Late(delay, body) => {
                    thread::sleep(Duration::from_millis(*delay));
                    respond(200, body)
                }
                NetworkError => Err(FetchError {
                    can_retry: true,
                    source: "fetch failed".into(),
                }),
            }
        };
        (Arc::new(fetch), requests)
    }

    fn look_up(
        cep: &str,
        answers: Vec<(&'static str, Answer)>,
    ) -> Result<AddressInfo, GetAddressInfoError> {
        fetch_address_info(cep, None, network(answers).0)
    }

    fn paulista() -> AddressInfo {
        AddressInfo {
            cep: "01310100".to_string(),
            state: "SP".to_string(),
            city: "São Paulo".to_string(),
            neighborhood: "Bela Vista".to_string(),
            street: "Avenida Paulista".to_string(),
        }
    }

    fn is_not_found(result: Result<AddressInfo, GetAddressInfoError>) -> bool {
        matches!(result, Err(GetAddressInfoError::NotFound(_)))
    }

    fn is_service_error(result: Result<AddressInfo, GetAddressInfoError>) -> bool {
        matches!(result, Err(GetAddressInfoError::Service(_)))
    }

    #[test]
    fn test_get_address_info_reads_each_provider() {
        let widenet = r#"{"status":200,"ok":true,"code":"01310-100","state":"SP","city":"São Paulo","district":"Bela Vista","address":"Avenida Paulista"}"#;
        for (name, host, body) in [
            ("viacep", "viacep.com.br/ws/01310100/json/", VIACEP),
            (
                "brasilapi",
                "brasilapi.com.br/api/cep/v1/01310100",
                BRASIL_API,
            ),
            (
                "widenet",
                "apps.widenet.com.br/busca-cep/api/cep/01310100.json",
                widenet,
            ),
        ] {
            let options = GetAddressInfoOptions {
                providers: Some(vec![name.to_string(), "other".to_string()]),
                ..Default::default()
            };
            let (fetch, requests) = network(vec![(host, Status(200, body))]);
            let address = fetch_address_info("CEP 01310-100", Some(options), fetch);
            assert_eq!(address, Ok(paulista()), "{name}");
            assert_eq!(requests.lock().unwrap().len(), 1);
        }
    }

    #[test]
    fn test_get_address_info_takes_the_first_good_answer() {
        let answers = vec![("viacep", Late(20, VIACEP)), ("brasilapi", Status(500, ""))];
        assert_eq!(look_up("01310100", answers), Ok(paulista()));
    }

    #[test]
    fn test_get_address_info_not_found() {
        for erro in [r#"{"erro":true}"#, r#"{"erro":"true"}"#, "{}", "null", "[]"] {
            let answers = vec![
                ("viacep", Status(200, erro)),
                ("brasilapi", Status(404, "")),
            ];
            assert!(is_not_found(look_up("01310100", answers)), "{erro}");
        }
        // A service that is down does not undo the answer of the other one.
        let answers = vec![
            ("viacep", Status(200, r#"{"erro":true}"#)),
            ("brasilapi", Status(500, "")),
        ];
        assert!(is_not_found(look_up("01310100", answers)));
    }

    #[test]
    fn test_get_address_info_refuses_another_address() {
        let elsewhere = r#"{"cep":"99999-999","uf":"PR","localidade":"Curitiba"}"#;
        let answers = vec![
            ("viacep", Status(200, elsewhere)), // the CEP is of Rio Grande do Sul
            ("brasilapi", Status(404, "")),
        ];
        assert!(is_not_found(look_up("99999999", answers)));

        let answers = vec![
            ("viacep", Status(200, VIACEP)),
            ("brasilapi", Status(200, BRASIL_API)),
        ];
        assert!(is_not_found(look_up("01310101", answers)));
    }

    #[test]
    fn test_get_address_info_service_failure() {
        // The 404 of BrasilAPI may be a failure of its own.
        let answers = vec![("viacep", Status(500, "")), ("brasilapi", Status(404, ""))];
        assert!(is_service_error(look_up("01310100", answers)));

        let answers = vec![
            ("viacep", Status(200, "<html>")),
            ("brasilapi", Status(503, "")),
        ];
        assert!(is_service_error(look_up("01310100", answers)));
    }

    #[test]
    fn test_get_address_info_tries_again() {
        let (fetch, requests) = network(vec![
            ("viacep", NetworkError),
            ("brasilapi", Status(500, "")),
        ]);
        assert!(is_service_error(fetch_address_info(
            "01310100", None, fetch
        )));
        let requests = requests.lock().unwrap();
        let count = |host: &str| requests.iter().filter(|url| url.contains(host)).count();
        assert_eq!(count("viacep"), 3);
        assert_eq!(count("brasilapi"), 1); // an answer, even an error, is not tried again
    }

    #[test]
    fn test_get_address_info_timeout() {
        let options = |timeout_ms| GetAddressInfoOptions {
            timeout_ms: Some(timeout_ms),
            ..Default::default()
        };
        let answers = || vec![("viacep", Late(400, VIACEP)), ("brasilapi", NetworkError)];

        let start = Instant::now();
        let result = fetch_address_info("01310100", Some(options(20)), network(answers()).0);
        assert!(is_service_error(result));
        assert!(start.elapsed() < Duration::from_millis(300));

        let result = fetch_address_info("01310100", Some(options(u64::MAX)), network(answers()).0);
        assert_eq!(result, Ok(paulista()));
    }

    #[test]
    fn test_get_address_info_validation() {
        let options = |providers: Option<Vec<String>>, timeout_ms| {
            Some(GetAddressInfoOptions {
                providers,
                timeout_ms,
            })
        };
        for (cep, options) in [
            ("", None),
            ("0131010", None),
            ("013101000", None),
            ("01310100", options(Some(Vec::new()), None)),
            ("01310100", options(Some(vec!["ViaCEP".to_string()]), None)),
            ("01310100", options(None, Some(0))),
        ] {
            let (fetch, requests) = network(Vec::new());
            let result = fetch_address_info(cep, options, fetch);
            assert!(matches!(result, Err(GetAddressInfoError::Validation(_))));
            assert!(requests.lock().unwrap().is_empty());
        }
    }

    fn params(federal_unit: &str, city: &str, street: &str) -> GetInfoByAddressParams {
        GetInfoByAddressParams {
            federal_unit: federal_unit.to_string(),
            city: city.to_string(),
            street: street.to_string(),
        }
    }

    #[test]
    fn test_get_info_by_address() {
        const BODY: &str = r#"[{"cep":"01310-100","logradouro":"Avenida Paulista","complemento":"","bairro":"Bela Vista","localidade":"São Paulo","uf":"SP","ddd":"11","zona":"centro"}]"#;
        let (fetch, requests) = network(vec![("viacep", Status(200, BODY))]);
        let result =
            fetch_info_by_address(params(" sp ", " São Paulo", "Praça 1/2 d'Água"), &*fetch);

        let addresses = result.unwrap();
        assert_eq!(addresses.len(), 1);
        assert_eq!(addresses[0].cep, "01310-100");
        assert_eq!(addresses[0].ddd.as_deref(), Some("11"));
        assert_eq!(addresses[0].ibge, None);
        assert_eq!(addresses[0].other["zona"], "centro");
        assert_eq!(
            *requests.lock().unwrap(),
            ["https://viacep.com.br/ws/SP/Sao%20Paulo/Praca%201%2F2%20d'Agua/json/"]
        );

        // The record goes out as it came in.
        let record: Value = serde_json::from_str(BODY).unwrap();
        assert_eq!(serde_json::to_value(&addresses).unwrap(), record);
    }

    #[test]
    fn test_get_info_by_address_errors() {
        let look_up = |answer| {
            let (fetch, _) = network(vec![("viacep", answer)]);
            fetch_info_by_address(params("SP", "São Paulo", "Paulista"), &*fetch).unwrap_err()
        };
        let not_found = look_up(Status(200, "[]"));
        assert!(matches!(not_found, GetInfoByAddressError::NotFound(_)));
        assert_eq!(not_found.to_string(), "SP - São Paulo - Paulista");
        assert!(matches!(
            look_up(Status(200, r#"{"erro":true}"#)),
            GetInfoByAddressError::NotFound(_)
        ));
        assert!(matches!(
            look_up(Status(400, "")),
            GetInfoByAddressError::Status(400)
        ));
        for answer in [Status(200, "<html>"), NetworkError] {
            let error = look_up(answer);
            assert!(matches!(error, GetInfoByAddressError::Request(_)));
            assert!(error.source().is_some());
        }
    }

    #[test]
    fn test_get_info_by_address_validation() {
        for params in [
            params("XX", "São Paulo", "Paulista"),
            params("", "São Paulo", "Paulista"),
            params("SP", "SP ", "Paulista"),
            params("SP", "São Paulo", "  "),
        ] {
            let (fetch, requests) = network(Vec::new());
            let result = fetch_info_by_address(params, &*fetch);
            assert!(matches!(result, Err(GetInfoByAddressError::Validation(_))));
            assert!(requests.lock().unwrap().is_empty());
        }
    }
}
