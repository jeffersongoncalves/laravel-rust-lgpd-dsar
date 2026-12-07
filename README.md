![Laravel Rust LGPD DSAR](banners/laravel-rust-lgpd-dsar.png)

# Laravel Rust LGPD DSAR

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-lgpd-dsar?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-lgpd-dsar/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-lgpd-dsar/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-lgpd-dsar/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-lgpd-dsar?style=flat-square)](LICENSE.md)

LGPD data subject requests (art. 18) for [Laravel for Rust](https://laravel.com/rust): open a request, verify the requester, fulfil access and portability (a JSON export written to a disk) and anonymization and deletion (the privacy engine's erasure) on their own, answer the other rights by hand, track the 15-day deadline (art. 19, II) and list overdue requests. Exports and erasure run on [laravel-rust-privacy](https://github.com/jeffersongoncalves/laravel-rust-privacy) over the models declared on [laravel-rust-lgpd](https://github.com/jeffersongoncalves/laravel-rust-lgpd).

Rust port of [jeffersongoncalves/laravel-lgpd-dsar](https://github.com/jeffersongoncalves/laravel-lgpd-dsar).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-lgpd = { git = "https://github.com/jeffersongoncalves/laravel-rust-lgpd" }
laravel-rust-lgpd-dsar = { git = "https://github.com/jeffersongoncalves/laravel-rust-lgpd-dsar" }
```

```rust
use laravel_rust_lgpd::{Field, LgpdServiceProvider, ModelSpec, Strategy};
use laravel_rust_lgpd_dsar::LgpdDsarServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(
            LgpdServiceProvider::new()
                .model(ModelSpec::new("User", "users").field(Field::new("email").anonymize(Strategy::Mask)))
                .model(ModelSpec::new("Order", "orders").field(Field::new("address"))),
        );
        // A subject's data: their own row (a model named like the subject's kind) plus related rows.
        providers.add(LgpdDsarServiceProvider::new().related("Order", "user_id"));
    })
```

The provider adds the `lgpd_dsar_requests` migration and `lgpd:dsar-overdue` (schedule it daily if you want a reminder).

| Env | Default | |
|---|---|---|
| `LGPD_DSAR_DEADLINE_DAYS` | `15` | Days to answer (art. 19, II) |
| `LGPD_DSAR_DISK` | default disk | Where exports are written |
| `LGPD_DSAR_DIRECTORY` | `lgpd/dsar` | Directory of the export files |

## Usage

```rust
use laravel_rust_lgpd_dsar::{self as dsar, RequestType, Requester};
use laravel_rust_privacy::Subject;

let mut request = dsar::open(RequestType::Access, None, Requester {
    name: Some("Ana".into()),
    email: Some("ana@example.com".into()),
    details: None,
}).await?;

dsar::verify(&mut request, Some(&Subject::new("User", user.id))).await?;  // identity checked
dsar::fulfil(&mut request, Some("Sent by email")).await?;                   // writes lgpd/dsar/request-1.json
request.export_path;                                                         // Some("lgpd/dsar/request-1.json")

// Deletion / anonymization: fulfil() erases every record of the subject.
// Confirmation, correction, sharing and consent information/revocation are answered by hand:
dsar::complete(&mut request, Some("Only our payment processor.")).await?;
dsar::reject(&mut request, "Identity not confirmed").await?;

dsar::overdue().await?;                 // open requests past due_at
dsar::export(&subject).await?;          // {"User": [{..}], "Order": [{..}, {..}]}
dsar::erase(&subject).await?;           // number of records anonymized
```

## Errors

Every function returns `laravel::Result`. `fulfil` fails for a closed or unverified request, a type answered by hand, or a request without a subject; `complete` and `reject` fail for a closed request. Erasure follows each field's strategy and is tombstoned and audited by the engine.

Differences from the PHP package: subjects are `Subject { kind, id }` (no morph relation) and related records are declared with `.related(model, column)` instead of a `ResolvesDataSubject` contract; there are no events (read the returned request, or call `overdue()`).

## Testing

```bash
cargo test
```

On Windows, run the database tests in Docker (`rust:1`); SQLite paths on `D:\` trip the test database.

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
