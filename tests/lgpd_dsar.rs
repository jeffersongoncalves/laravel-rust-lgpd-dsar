use laravel::config::Env;
use laravel::db::{self, values};
use laravel::testing::prelude::*;
use laravel_rust_lgpd::{Field, LgpdServiceProvider, ModelSpec, Strategy};
use laravel_rust_lgpd_dsar::{
    LgpdDsarServiceProvider, RequestType, Requester, complete, export, fulfil, open, overdue,
    reject, verify,
};
use laravel_rust_privacy::Subject;

fn app() -> Application {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "testing"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
            ("SESSION_DRIVER", "memory"),
            ("DB_CONNECTION", "primary"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("LGPD_DSAR_DEADLINE_DAYS", "0"),
        ]))
        .with_providers(|providers| {
            providers.add(
                LgpdServiceProvider::new()
                    .model(
                        ModelSpec::new("User", "users")
                            .field(Field::new("email").anonymize(Strategy::Mask)),
                    )
                    .model(ModelSpec::new("Order", "orders").field(Field::new("address"))),
            );
            providers.add(LgpdDsarServiceProvider::new().related("Order", "user_id"));
        })
        .refresh_database()
        .create()
}

async fn seed() -> laravel::Result<()> {
    let connection = db::default_connection()?;
    connection
        .schema()
        .create("users", |table| {
            table.id();
            table.string("email").nullable();
            table.timestamps();
        })
        .await?;
    connection
        .schema()
        .create("orders", |table| {
            table.id();
            table.big_integer("user_id");
            table.string("address").nullable();
            table.timestamps();
        })
        .await?;
    db::table("users")
        .insert(values! { email: "ana@example.com" })
        .await?;
    for address in ["Rua A, 1", "Rua B, 2"] {
        db::table("orders")
            .insert(values! { user_id: 1_i64, address: address })
            .await?;
    }
    Ok(())
}

#[tokio::test]
async fn access_exports_and_deletion_erases_the_subjects_records() {
    app()
        .scope(async || {
            seed().await?;
            laravel::storage::fake("local")?;
            let ana = Subject::new("User", 1);

            let data = export(&ana).await?;
            assert_eq!(data["User"][0]["email"], "ana@example.com");
            assert_eq!(data["Order"].as_array().map(Vec::len), Some(2));

            let mut access = open(RequestType::Access, None, Requester::default()).await?;
            assert!(fulfil(&mut access, None).await.is_err(), "not verified yet");
            verify(&mut access, Some(&ana)).await?;
            fulfil(&mut access, Some("Sent by email")).await?;
            assert_eq!(access.status, "completed");
            assert_eq!(
                access.export_path.as_deref(),
                Some("lgpd/dsar/request-1.json")
            );
            let file = laravel::storage::default_disk()?
                .get(access.export_path.as_deref().unwrap())
                .await?;
            assert!(String::from_utf8_lossy(&file).contains("Rua B, 2"));
            assert!(fulfil(&mut access, None).await.is_err(), "already closed");

            let mut deletion =
                open(RequestType::Deletion, Some(&ana), Requester::default()).await?;
            verify(&mut deletion, None).await?;
            fulfil(&mut deletion, None).await?;
            let data = export(&ana).await?;
            assert_eq!(data["User"][0]["email"], "a**************");
            assert!(data["Order"][0]["address"].is_null());
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn manual_requests_are_completed_or_rejected_and_tracked_when_overdue() {
    app()
        .scope(async || {
            let requester = Requester {
                name: Some("Ana".into()),
                email: Some("ana@example.com".into()),
                details: Some("Who did you share my data with?".into()),
            };
            let mut sharing = open(RequestType::SharingInformation, None, requester).await?;
            verify(&mut sharing, Some(&Subject::new("User", 1))).await?;
            assert!(
                fulfil(&mut sharing, None).await.is_err(),
                "answered by hand"
            );

            assert_eq!(overdue().await?.len(), 1, "deadline of 0 days");
            complete(&mut sharing, Some("Only our payment processor.")).await?;
            assert!(overdue().await?.is_empty());

            let mut correction = open(RequestType::Correction, None, Requester::default()).await?;
            reject(&mut correction, "Identity not confirmed").await?;
            assert_eq!(correction.status, "rejected");
            assert!(complete(&mut correction, None).await.is_err());
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
