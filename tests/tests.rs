use std::time::Duration;

use crate::common::discord::{ResponseType, run_mock_discord_api};
use crate::common::start_testing_server;

pub mod common;

#[test]
fn tables_created() {
    let server = start_testing_server(false);
    println!("wesad started");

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
fn discord_status_post_wait() {
    let wesad = start_testing_server(false);
    let (discord_port, _rx) = run_mock_discord_api(ResponseType::Success);

    let session = wesad.get_inner().wait_lock();
    let connection = session.get_connection();

    common::insert_test_webhook(connection, &discord_port);

    drop(session);

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let sleep = tokio::time::sleep(Duration::from_millis(5000));
        tokio::pin!(sleep);

        tokio::select! {
            _ = &mut sleep => {
                panic!("Message id timed out after 5sec");
            }
            msg = common::check_for_new_msg_id(wesad.get_inner()) => {
                assert_eq!(msg, "123456789");
            }
        };
    })
}
