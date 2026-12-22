use super::*;
use crate::{errors::Error::DatabaseErr, path::PathBuf};

pub(super) fn init_db_from_existing(db_path: &PathBuf) -> Result<Connection, errors::Error> {
    let connection = sqlite::Connection::open(db_path).unwrap();

    // Verify the structure of the existing database
    validate_schema_from_connection(&connection)?;
    // Set all records as orphaned until they can be corrected by the config pass
    write::set_all_orphaned(&connection, TAB_WEBHOOKS)?;
    write::set_all_orphaned(&connection, TAB_TAGS)?;

    Ok(connection)
}

pub(super) fn init_db_from_fresh(db_path: &PathBuf) -> Result<Connection, errors::Error> {
    let _ = std::fs::File::create_new(db_path).unwrap();
    let connection = sqlite::Connection::open(db_path).unwrap();

    create_webhook_parent_table(&connection)?;
    create_tag_table(&connection)?;

    Ok(connection)
}

pub(crate) fn create_webhook_parent_table(connection: &Connection) -> Result<(), errors::Error> {
    debug!("Creating webhook parent table");
    let query = get_webhook_table_schema_string();

    connection
        .execute(query)
        .expect("Static table creation should not fail");

    Ok(())
}

pub(crate) fn create_tag_table(connection: &Connection) -> Result<(), errors::Error> {
    debug!("Creating webhook tag table");
    let query = get_tag_table_schema_string();

    connection
        .execute(query)
        .expect("Static table creation should not fail");

    Ok(())
}

pub(super) fn validate_schema_from_connection(
    connection: &Connection,
) -> Result<(), errors::Error> {
    validate_table(connection, Tables::Webhooks)?;
    validate_table(connection, Tables::Tags)?;

    Ok(())
}

fn validate_table(connection: &Connection, table: super::Tables) -> Result<(), errors::Error> {
    let query = format!("select sql from sqlite_master where type='table' and name='{table}'");

    let mut statement = connection.prepare(query).expect("Static query");

    if let Ok(sqlite::State::Row) = statement.next() {
        let sql = statement
            .read::<String, usize>(0)
            .expect("Checked for Row above, 0th entry");

        let target_sql = match table {
            Tables::Webhooks => get_webhook_table_schema_string(),
            Tables::Tags => get_tag_table_schema_string(),
        };

        if sql != target_sql {
            return Err(DatabaseErr(format!(
                "Persistent database table '{table}' is not correctly formatted.",
            )));
        }
    }

    Ok(())
}

fn get_webhook_table_schema_string() -> String {
    format!(
        "CREATE TABLE {TAB_WEBHOOKS} 
            (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            {COL_WEBHOOK_NAME} VARCHAR(20),
            {COL_WEBHOOK_URL} VARCHAR(150),
            {COL_WEBHOOK_TYPE} VARCHAR(10),
            {COL_PATH} VARCHAR(200),
            {COL_PERIOD} REAL,
            {COL_ORPHANED} INTEGER,
            {COL_MESSAGE_ID} TEXT,
            {COL_LAST} TEXT
            )"
    )
}

fn get_tag_table_schema_string() -> String {
    format!(
        "CREATE TABLE {TAB_TAGS} (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        {COL_WEBHOOK_NAME} VARCHAR(20),
        {COL_WEBHOOK_TAG} VARCHAR(40),
        {COL_WEBHOOK_TAG_VALUE} VARCHAR(10),
        {COL_ORPHANED} INTEGER
        )"
    )
}

#[cfg(test)]
mod tests {
    use crate::tests::utils::start_wesad_with_test_db;

    #[test]
    fn validate_webhooks_table() {
        // Assemble
        let server = start_wesad_with_test_db(None);
        let session = server.get_inner().wait_lock();

        // Execute
        let result = super::validate_schema_from_connection(session.get_connection());

        // Assert
        assert!(result.is_ok());
    }

    #[test]
    fn validate_webhooks_table_missing_column() {
        // Assemble
        let server = start_wesad_with_test_db(None);

        let query = format!(
            "ALTER TABLE {} DROP COLUMN {};",
            super::TAB_WEBHOOKS,
            super::COL_WEBHOOK_TYPE
        );

        let session = server.get_inner().wait_lock();

        let mut statement = session
            .get_connection()
            .prepare(query)
            .expect("Static query");

        statement.next().unwrap();

        // Execute
        let result = super::validate_schema_from_connection(session.get_connection());

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn validate_webhooks_table_column_typo_capitalization() {
        // Assemble
        let server = start_wesad_with_test_db(None);

        let query = format!(
            "ALTER TABLE {} RENAME COLUMN {} TO 'tYpe';",
            super::TAB_WEBHOOKS,
            super::COL_WEBHOOK_TYPE
        );

        let session = server.get_inner().wait_lock();

        let mut statement = session
            .get_connection()
            .prepare(query)
            .expect("Static query");

        statement.next().unwrap();

        // Execute
        let result = super::validate_schema_from_connection(session.get_connection());

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn validate_webhooks_table_column_typo_spelling() {
        // Assemble
        let server = start_wesad_with_test_db(None);

        let query = format!(
            "ALTER TABLE {} RENAME COLUMN {} TO 'ttype';",
            super::TAB_WEBHOOKS,
            super::COL_WEBHOOK_TYPE
        );

        let session = server.get_inner().wait_lock();

        let mut statement = session
            .get_connection()
            .prepare(query)
            .expect("Static query");

        statement.next().unwrap();

        // Execute
        let result = super::validate_schema_from_connection(session.get_connection());

        // Assert
        assert!(result.is_err());
    }
}
