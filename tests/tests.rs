use wesad::client::TagValue;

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

// #[test]
// fn meow() {
//     wesad::tests::start_wesad_with_test_db(None);
// }

#[test]
fn discord_status_post_wait_for_message_id() {
    let wesad = start_wesad_with_test_db(None);
    let (discord_port, rx) = run_mock_discord_api(ResponseType::Success);

    common::database::insert_test_webhook_with_mock_url(wesad.get_inner(), &discord_port);

    let msg = common::timeouts::new_message_id(wesad.get_inner(), TIMEOUT_5S);

    assert_eq!(msg, "123456789")
}

/// client_send_tags test effectively checks both the /util/health
/// endpoint as well as the /tags/{webhook} endpoint.
#[test]
fn client_send_tags() {
    let wesad = start_wesad_with_test_db(None);

    common::database::insert_test_webhook_no_url(wesad.get_inner());
    common::database::insert_test_tags(wesad.get_inner());
    while *wesad.get_inner().get_endpoint().get_port() == 0 {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    let endpoint = wesad.get_inner().get_endpoint().get();

    // Use the client API
    let client = wesad::client::Client::new_from_addr(&endpoint).expect("Client failed to build");
    let tags: Vec<TagValue> = vec![TagValue::new("never", "gonna give you up")];
    client.send_tags("astley", tags);

    // Check the results
    let tag_value = common::timeouts::tag_value(wesad.get_inner(), TIMEOUT_5S, "astley", "never");

    assert_eq!(tag_value, "gonna give you up");
}
