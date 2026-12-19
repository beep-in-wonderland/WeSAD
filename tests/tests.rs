use crate::common::discord::{ResponseType, run_mock_discord_api};
use crate::common::start_wesad_with_test_db;

pub mod common;

pub const TIMEOUT_5S: tokio::time::Duration = tokio::time::Duration::from_secs(5);

#[test]
fn tables_created() {
    let server = start_wesad_with_test_db(None);

    let query = r#"
    SELECT 
        name
    FROM 
        sqlite_schema
    WHERE 
        type ='table' AND 
        name NOT LIKE 'sqlite_%'
    ORDER BY name ASC;
    "#;

    let guard = server.get_inner().wait_lock();
    let mut statement = guard.get_connection().prepare(query).unwrap();
    println!("Test statement prepared");

    statement.next().unwrap();
    assert_eq!(statement.read::<String, usize>(0).unwrap(), "tags");

    statement.next().unwrap();
    assert_eq!(statement.read::<String, usize>(0).unwrap(), "webhooks");
}

#[test]
fn discord_status_post_wait_for_message_id() {
    let wesad = start_wesad_with_test_db(None);
    let (discord_port, _rx) = run_mock_discord_api(ResponseType::Success);

    common::database::insert_test_webhook(wesad.get_inner(), &discord_port);

    let msg = common::timeouts::new_message_id(wesad.get_inner(), TIMEOUT_5S);

    assert_eq!(msg, "123456789")
}
