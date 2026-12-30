# Contributing to Brazilian Utils - Rust

Thank you for your interest in contributing to Brazilian Utils! This document provides guidelines and instructions for contributing.

## Getting Started

1. Fork the repository
2. Clone your fork: `git clone https://github.com/YOUR_USERNAME/brazilian-utils-rust.git`
3. Create a new branch: `git checkout -b feature/my-feature`
4. Make your changes
5. Run tests: `cargo test`
6. Run formatting: `cargo fmt`
7. Run lints: `cargo clippy`
8. Commit your changes: `git commit -m "Add my feature"`
9. Push to your fork: `git push origin feature/my-feature`
10. Open a Pull Request

## Development Setup

### Prerequisites

- Rust 1.70 or higher
- Cargo (comes with Rust)

### Installing Dependencies

```bash
cargo build
```

### Running Tests

```bash
# Run all tests
cargo test

# Run tests for a specific module
cargo test cpf

# Run with output
cargo test -- --nocapture

# Run doc tests only
cargo test --doc
```

### Code Quality

Before submitting a PR, ensure your code passes all checks:

```bash
# Format code
cargo fmt

# Check formatting without modifying files
cargo fmt -- --check

# Run clippy for lints
cargo clippy --all-targets --all-features

# Run clippy with warnings as errors
cargo clippy --all-targets --all-features -- -D warnings
```

## Continuous Integration

All Pull Requests automatically run through our CI pipeline which includes:

- **Testing**: Tests on Ubuntu, Windows, and macOS with stable and beta Rust
- **Formatting**: Ensures code follows Rust formatting standards
- **Linting**: Runs clippy to catch common mistakes and non-idiomatic code
- **Data generators**: Checks and tests `xtask/`, without downloading anything
- **Coverage**: Generates code coverage reports

Your PR must pass all CI checks before it can be merged.

## Code Style

We follow the standard Rust style guide. Key points:

- Use 4 spaces for indentation
- Line length should not exceed 100 characters when possible
- Use descriptive variable names
- Add documentation comments for public APIs
- Include examples in documentation when appropriate

### Documentation

All public functions should have:

- A summary line
- Parameter descriptions
- Return value description
- At least one example in doc tests

Example:

```rust
/// Validates a Brazilian CPF number.
///
/// # Arguments
///
/// * `cpf` - A string slice containing the CPF to validate
///
/// # Returns
///
/// `true` if the CPF is valid, `false` otherwise
///
/// # Example
///
/// ```
/// use brazilian_utils::cpf;
///
/// assert!(cpf::is_valid("11144477735"));
/// assert!(!cpf::is_valid("00000000000"));
/// ```
pub fn is_valid(cpf: &str) -> bool {
    // Implementation
}
```

## Testing Guidelines

- Write unit tests for all new functionality
- Include edge cases in your tests
- Test invalid input handling
- Add doc tests for examples
- Aim for high code coverage

### Test Organization

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_input() {
        // Test valid cases
    }

    #[test]
    fn test_invalid_input() {
        // Test invalid cases
    }

    #[test]
    fn test_edge_cases() {
        // Test edge cases
    }
}
```

## Adding New Modules

When adding a new Brazilian document or utility:

1. Create a new file in `src/` (e.g., `src/new_module.rs`)
2. Add module declaration in `src/lib.rs`: `pub mod new_module;`
3. Implement the following functions (as applicable):
   - `is_valid()` - Validation
   - `format()` - Formatting
   - `generate()` - Random generation
   - `parse()` - Symbol removal
4. Add comprehensive tests
5. Add doc tests with examples
6. Create a demo example in `examples/` directory
7. Update README.md with the new module information
8. Add integration tests in `src/lib.rs`

## API Contract

`api-contract/` holds the test cases that every Brazilian Utils library shares, copied from [brazilian-utils/docs](https://github.com/brazilian-utils/docs). `tests/api_contract.rs` runs them with `cargo test`, one test per case.

```bash
# One function of the contract
cargo test --test api_contract cpf.isValid

# Every case, including the ones listed in skip.json
API_CONTRACT_NO_SKIP=1 cargo test --test api_contract
```

- Do not edit `api-contract/cases`: the contract changes in the docs repository.
- `api-contract/skip.json` lists each case that does not pass, with the reason. `not expressible in Rust` is a value that the type of the argument does not accept.
- When you add a function of the contract, register it in `registry()`, in `tests/api_contract.rs`.
- `api-contract/javascript/cases.json` adds more cases for holidays, business days and the list of banks, with the answers of the JavaScript library. `api-contract/javascript/generate.mjs` writes it from a checkout of that library; the file has the version and the commit it came from.

## Data Tables

The files below are generated from their official source by `xtask/`, a separate crate that is not published. Do not edit them by hand:

| Table | File in `src/data` | Source | File `--from` reads |
|---|---|---|---|
| `banks` | `banks.json` | Banco Central, ParticipantesSTR | `ParticipantesSTR.csv` |
| `cbo` | `cbo.json` | MTE, CBO 2002 | `CBO2002 - Ocupacao.csv` |
| `cest` | `cest.json` | CONFAZ, Convênio ICMS 142/18 | `CV142_18.html` |
| `cfop` | `cfop.json` | CONFAZ, Convênio SINIEF s/nº 1970 | `cfop_cvsn_1-6.24.html` |
| `cid10` | `cid10.json` | DATASUS, CID-10 V2008 | `CID10CSV.zip` |
| `ibs_cbs` | `cstIbsCbs.json`, `classTrib.json` | Portal Nacional da NF-e | `diversos.html`, `informes_tecnicos.html`, `classificacao_tributaria.xlsx` |
| `isbn_ranges` | `isbnRanges.json` | International ISBN Agency, RangeMessage | `export_rangemessage.xml` |
| `legal_natures` | `legalNature.json` | IBGE/CONCLA, Natureza Jurídica 2021 | `CONCLA-TNJ2021-EstruturaDetalhada.pdf` |
| `municipalities` | `municipalities.json` | IBGE, API de localidades | `municipios.json` |
| `municipality_area_codes` | `municipalityAreaCodes.json` | Anatel, PGCN | `pgcn.zip` |
| `nbs` | `nbs.json` | MDIC, NBS 2.0 | `NBSa_2-0.csv` |
| `ncm` | `ncm.json` | Portal Único Siscomex | `ncm.json` |
| `service_items` | `serviceItems.json` | Sistema Nacional NFS-e, ANEXO B | `documentacao-atual.html`, `anexo_b.xlsx` |

```bash
# Every table
cargo run --manifest-path xtask/Cargo.toml -- all

# One table
cargo run --manifest-path xtask/Cargo.toml -- municipality_area_codes

# From files that are already in a folder
cargo run --manifest-path xtask/Cargo.toml -- --from ~/Downloads municipality_area_codes
```

- A generator fails, without writing anything, when the source is unavailable, has another layout or has too few entries.
- A table that did not change keeps its file as it is, `fetchedAt` included.
- `cid10` only accepts the archive whose SHA-256 is in `xtask/src/cid10.rs`. The four `U07` codes are copied by hand from another DATASUS table.
- `cbo` only works with `--from`, because the site asks for a reCAPTCHA, and only accepts the file whose SHA-256 is in `xtask/src/cbo.rs`.
- CONFAZ (`cest` and `cfop`) refuses the addresses of cloud servers, and DATASUS (`cid10`) most of them: run these from a network in Brazil, or download the files and use `--from`.
- The retired codes of `legal_natures` are copied by hand from the CONCLA correspondence tables.

The other files of `src/data` do not have a generator yet; each one cites its source.

When adding a table, add its generator to `xtask/src/`, with tests that do not need the network, and list it here.

## Module Structure Template

```rust
//! Brief description of the module.
//!
//! More detailed description if needed.

/// Validates a Brazilian [document name].
///
/// # Arguments
///
/// * `value` - Description
///
/// # Returns
///
/// `true` if valid, `false` otherwise
///
/// # Example
///
/// ```
/// use brazilian_utils::module_name;
///
/// assert!(module_name::is_valid("valid_value"));
/// ```
pub fn is_valid(value: &str) -> bool {
    // Implementation
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid() {
        // Tests
    }
}
```

## Commit Message Guidelines

- Use clear and descriptive commit messages
- Start with a verb in present tense (e.g., "Add", "Fix", "Update")
- Reference issues when applicable (e.g., "Fix #123")

Examples:
- `Add voter_id validation module`
- `Fix CPF checksum calculation`
- `Update documentation for CNPJ module`
- `Refactor license_plate conversion logic`

## Pull Request Process

1. Update the README.md if you're adding new functionality
2. Add or update tests as necessary
3. Ensure all tests pass locally
4. Update documentation
5. Create a pull request with a clear title and description
6. Link any related issues
7. Wait for CI to pass
8. Address any review comments

## Questions or Problems?

- Open an issue for bugs or feature requests
- Use discussions for questions
- Check existing issues and PRs before creating new ones

## Code of Conduct

Please note that this project is released with a Contributor Code of Conduct. By participating in this project you agree to abide by its terms.

## License

By contributing, you agree that your contributions will be licensed under the MIT License.

---

## Contribuindo para Brazilian Utils - Rust

Obrigado pelo seu interesse em contribuir com Brazilian Utils! Este documento fornece diretrizes e instruções para contribuir.

## Começando

1. Faça um fork do repositório
2. Clone seu fork: `git clone https://github.com/SEU_USUARIO/brazilian-utils-rust.git`
3. Crie uma nova branch: `git checkout -b feature/minha-feature`
4. Faça suas alterações
5. Execute os testes: `cargo test`
6. Execute a formatação: `cargo fmt`
7. Execute os lints: `cargo clippy`
8. Faça commit das suas alterações: `git commit -m "Adiciona minha feature"`
9. Envie para seu fork: `git push origin feature/minha-feature`
10. Abra um Pull Request

## Configuração de Desenvolvimento

### Pré-requisitos

- Rust 1.70 ou superior
- Cargo (vem com o Rust)

### Instalando Dependências

```bash
cargo build
```

### Executando Testes

```bash
# Executar todos os testes
cargo test

# Executar testes de um módulo específico
cargo test cpf

# Executar com saída detalhada
cargo test -- --nocapture

# Executar apenas doc tests
cargo test --doc
```

### Qualidade de Código

Antes de enviar um PR, garanta que seu código passa em todas as verificações:

```bash
# Formatar código
cargo fmt

# Verificar formatação sem modificar arquivos
cargo fmt -- --check

# Executar clippy para lints
cargo clippy --all-targets --all-features

# Executar clippy com warnings como erros
cargo clippy --all-targets --all-features -- -D warnings
```

## Integração Contínua

Todos os Pull Requests passam automaticamente pelo nosso pipeline de CI que inclui:

- **Testes**: Testes no Ubuntu, Windows e macOS com Rust stable e beta
- **Formatação**: Garante que o código segue os padrões de formatação do Rust
- **Linting**: Executa clippy para detectar erros comuns e código não idiomático
- **Geradores de dados**: Verifica e testa `xtask/`, sem baixar nada
- **Cobertura**: Gera relatórios de cobertura de código

Seu PR deve passar em todas as verificações do CI antes de poder ser mesclado.

## Estilo de Código

Seguimos o guia de estilo padrão do Rust. Pontos principais:

- Use 4 espaços para indentação
- O comprimento da linha não deve exceder 100 caracteres quando possível
- Use nomes de variáveis descritivos
- Adicione comentários de documentação para APIs públicas
- Inclua exemplos na documentação quando apropriado

### Documentação

Todas as funções públicas devem ter:

- Uma linha de resumo
- Descrições dos parâmetros
- Descrição do valor de retorno
- Pelo menos um exemplo em doc tests

Exemplo:

```rust
/// Valida um número de CPF brasileiro.
///
/// # Argumentos
///
/// * `cpf` - Uma string slice contendo o CPF a ser validado
///
/// # Retorno
///
/// `true` se o CPF for válido, `false` caso contrário
///
/// # Exemplo
///
/// ```
/// use brazilian_utils::cpf;
///
/// assert!(cpf::is_valid("11144477735"));
/// assert!(!cpf::is_valid("00000000000"));
/// ```
pub fn is_valid(cpf: &str) -> bool {
    // Implementação
}
```

## Diretrizes de Testes

- Escreva testes unitários para toda nova funcionalidade
- Inclua casos extremos nos seus testes
- Teste o tratamento de entradas inválidas
- Adicione doc tests para exemplos
- Busque alta cobertura de código

### Organização de Testes

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_input() {
        // Teste casos válidos
    }

    #[test]
    fn test_invalid_input() {
        // Teste casos inválidos
    }

    #[test]
    fn test_edge_cases() {
        // Teste casos extremos
    }
}
```

## Adicionando Novos Módulos

Ao adicionar um novo documento brasileiro ou utilitário:

1. Crie um novo arquivo em `src/` (ex: `src/novo_modulo.rs`)
2. Adicione a declaração do módulo em `src/lib.rs`: `pub mod novo_modulo;`
3. Implemente as seguintes funções (conforme aplicável):
   - `is_valid()` - Validação
   - `format()` - Formatação
   - `generate()` - Geração aleatória
   - `parse()` - Remoção de símbolos
4. Adicione testes abrangentes
5. Adicione doc tests com exemplos
6. Crie um exemplo de demonstração no diretório `examples/`
7. Atualize o README.md com as informações do novo módulo
8. Adicione testes de integração em `src/lib.rs`

## Contrato da API

`api-contract/` tem os casos de teste que todas as bibliotecas Brazilian Utils compartilham, copiados de [brazilian-utils/docs](https://github.com/brazilian-utils/docs). `tests/api_contract.rs` executa esses casos com `cargo test`, um teste por caso.

```bash
# Uma função do contrato
cargo test --test api_contract cpf.isValid

# Todos os casos, inclusive os listados em skip.json
API_CONTRACT_NO_SKIP=1 cargo test --test api_contract
```

- Não edite `api-contract/cases`: o contrato muda no repositório docs.
- `api-contract/skip.json` lista cada caso que não passa, com o motivo. `not expressible in Rust` é um valor que o tipo do argumento não aceita.
- Ao adicionar uma função do contrato, registre-a em `registry()`, em `tests/api_contract.rs`.
- `api-contract/javascript/cases.json` acrescenta casos de feriados, dias úteis e lista de bancos, com as respostas da biblioteca JavaScript. `api-contract/javascript/generate.mjs` gera o arquivo a partir de um checkout dessa biblioteca; o arquivo registra a versão e o commit de origem.

## Tabelas de Dados

Os arquivos abaixo são gerados a partir da fonte oficial por `xtask/`, uma crate separada que não é publicada. Não os edite à mão:

| Tabela | Arquivo em `src/data` | Fonte | Arquivo que `--from` lê |
|---|---|---|---|
| `banks` | `banks.json` | Banco Central, ParticipantesSTR | `ParticipantesSTR.csv` |
| `cbo` | `cbo.json` | MTE, CBO 2002 | `CBO2002 - Ocupacao.csv` |
| `cest` | `cest.json` | CONFAZ, Convênio ICMS 142/18 | `CV142_18.html` |
| `cfop` | `cfop.json` | CONFAZ, Convênio SINIEF s/nº 1970 | `cfop_cvsn_1-6.24.html` |
| `cid10` | `cid10.json` | DATASUS, CID-10 V2008 | `CID10CSV.zip` |
| `ibs_cbs` | `cstIbsCbs.json`, `classTrib.json` | Portal Nacional da NF-e | `diversos.html`, `informes_tecnicos.html`, `classificacao_tributaria.xlsx` |
| `isbn_ranges` | `isbnRanges.json` | International ISBN Agency, RangeMessage | `export_rangemessage.xml` |
| `legal_natures` | `legalNature.json` | IBGE/CONCLA, Natureza Jurídica 2021 | `CONCLA-TNJ2021-EstruturaDetalhada.pdf` |
| `municipalities` | `municipalities.json` | IBGE, API de localidades | `municipios.json` |
| `municipality_area_codes` | `municipalityAreaCodes.json` | Anatel, PGCN | `pgcn.zip` |
| `nbs` | `nbs.json` | MDIC, NBS 2.0 | `NBSa_2-0.csv` |
| `ncm` | `ncm.json` | Portal Único Siscomex | `ncm.json` |
| `service_items` | `serviceItems.json` | Sistema Nacional NFS-e, ANEXO B | `documentacao-atual.html`, `anexo_b.xlsx` |

```bash
# Todas as tabelas
cargo run --manifest-path xtask/Cargo.toml -- all

# Uma tabela
cargo run --manifest-path xtask/Cargo.toml -- municipality_area_codes

# A partir de arquivos que já estão em uma pasta
cargo run --manifest-path xtask/Cargo.toml -- --from ~/Downloads municipality_area_codes
```

- O gerador falha, sem escrever nada, quando a fonte está fora do ar, mudou de formato ou tem poucas entradas.
- Uma tabela que não mudou mantém o arquivo como está, inclusive o `fetchedAt`.
- `cid10` só aceita o arquivo cujo SHA-256 está em `xtask/src/cid10.rs`. Os quatro códigos `U07` são copiados à mão de outra tabela do DATASUS.
- `cbo` só funciona com `--from`, porque o site pede reCAPTCHA, e só aceita o arquivo cujo SHA-256 está em `xtask/src/cbo.rs`.
- O CONFAZ (`cest` e `cfop`) recusa os endereços de servidores na nuvem, e o DATASUS (`cid10`) quase todos: rode esses de uma rede no Brasil, ou baixe os arquivos e use `--from`.
- Os códigos extintos de `legal_natures` são copiados à mão das tabelas de correspondência da CONCLA.

Os outros arquivos de `src/data` ainda não têm gerador; cada um cita sua fonte.

Ao adicionar uma tabela, adicione o gerador em `xtask/src/`, com testes que não precisem de rede, e inclua-a aqui.

## Template de Estrutura de Módulo

```rust
//! Breve descrição do módulo.
//!
//! Descrição mais detalhada se necessário.

/// Valida um [nome do documento] brasileiro.
///
/// # Argumentos
///
/// * `value` - Descrição
///
/// # Retorno
///
/// `true` se válido, `false` caso contrário
///
/// # Exemplo
///
/// ```
/// use brazilian_utils::nome_modulo;
///
/// assert!(nome_modulo::is_valid("valor_valido"));
/// ```
pub fn is_valid(value: &str) -> bool {
    // Implementação
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid() {
        // Testes
    }
}
```

## Diretrizes de Mensagens de Commit

- Use mensagens de commit claras e descritivas
- Comece com um verbo no presente (ex: "Adiciona", "Corrige", "Atualiza")
- Referencie issues quando aplicável (ex: "Corrige #123")

Exemplos:
- `Adiciona módulo de validação de título de eleitor`
- `Corrige cálculo do dígito verificador do CPF`
- `Atualiza documentação do módulo CNPJ`
- `Refatora lógica de conversão de placa de veículo`

## Processo de Pull Request

1. Atualize o README.md se estiver adicionando nova funcionalidade
2. Adicione ou atualize testes conforme necessário
3. Garanta que todos os testes passam localmente
4. Atualize a documentação
5. Crie um pull request com um título e descrição claros
6. Vincule quaisquer issues relacionadas
7. Aguarde o CI passar
8. Responda a quaisquer comentários da revisão

## Dúvidas ou Problemas?

- Abra uma issue para bugs ou solicitações de recursos
- Use as discussões para perguntas
- Verifique issues e PRs existentes antes de criar novos

## Código de Conduta

Por favor, note que este projeto possui um Código de Conduta do Contribuidor. Ao participar deste projeto, você concorda em seguir seus termos.

## Licença

Ao contribuir, você concorda que suas contribuições serão licenciadas sob a Licença MIT.
