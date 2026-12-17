use std::sync::Arc;
use std::thread::JoinHandle;

mod common;

#[test]
fn tables_created() {
    let server = common::start_testing_server();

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

    let guard = server.inner.wait_lock();
    let mut statement = guard.get_connection().prepare(query).unwrap();

    statement.next().unwrap();
    assert_eq!(statement.read::<String, usize>(0).unwrap(), "tags");

    statement.next().unwrap();
    assert_eq!(statement.read::<String, usize>(0).unwrap(), "webhooks");
}
