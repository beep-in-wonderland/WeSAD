/// All functions that read from the database.
///
/// Functions should return an Option<T> where:
///     Some() when a result is availble
///     None   when no result was found
///
/// The functions in this module are split roughly into three categories:
///     - Single row, single column
///     - Single row, all columns
///     - Full row, all columns
///
/// Single column reads are intended to read a single column and are keyed
/// in a way that only a single Row is returned by the query. For example
/// when querying the `webhooks` table, specifying the `webhook` and `type`
/// will uniquely point to a record in the table. Thus, both these fields are
/// required for the `webhook_column` function.
///
/// Single row, all columns: Intended to read
use crate::client::TagValue;
use crate::errors::Error::DatabaseErr;
use crate::webhook;

use super::*;

/// Fetches the first entry of `column` for the given `webhook` inside the webhooks database table.
///
/// Returns `None` if a matching entry could not be found.
pub fn webhook_column(
    session: &Session,
    webhook: &str,
    column: &WebhookColumns,
    webhook_type: webhook::WebhookType,
) -> Option<String> {
    let query = format!(
        "SELECT {column} FROM {TAB_WEBHOOKS} WHERE {COL_WEBHOOK_NAME} = :webhook AND {COL_WEBHOOK_TYPE} = '{webhook_type}' LIMIT 1"
    );

    let mut statement = session.connection.prepare(query).unwrap();

    statement
        .bind((":webhook", webhook))
        .expect("Static case, parsed input");

    match collect_column_results(&mut statement, 1) {
        Ok(ref mut v) => {
            if v.is_empty() {
                None
            } else {
                Some(std::mem::take(&mut v[0]))
            }
        }
        Err(_) => {
            warn!("Failed to read column data from webhook: '{webhook}' - '{column}'");

            None
        }
    }
}

/// Fetches the value of the tag specified by `webhook` and `tag`. Returns `None`
/// if there is no record associated with the query.
pub fn tag_value(session: &Session, webhook: &str, tag: &str) -> Option<String> {
    let query = format!(
        "SELECT 
            {COL_WEBHOOK_TAG_VALUE} 
        FROM 
            {TAB_TAGS} 
        WHERE 
            {COL_WEBHOOK_NAME} = :webhook
        AND
            {COL_WEBHOOK_TAG} = :tag"
    );

    let mut statement = session.get_connection().prepare(query).unwrap();

    statement
        .bind((":webhook", webhook))
        .expect("Simple string slice");
    statement.bind((":tag", tag)).expect("Simple string slice");

    match collect_column_results(&mut statement, 1) {
        Ok(ref mut v) => {
            if v.is_empty() {
                None
            } else {
                Some(std::mem::take(&mut v[0]))
            }
        }
        Err(_) => {
            warn!("Failed to read column data from webhook: '{webhook}' - '{tag}'");

            None
        }
    }
}

/// Helper function for public webhook_column and tag_value functions.
/// Collects all the results of a sqlite statement until the Done state
/// is achieved or num_results is matched.
fn collect_column_results<'a>(
    statement: &mut sqlite::Statement<'a>,
    num_results: usize,
) -> Result<Vec<String>, errors::Error> {
    let mut results: Vec<String> = Vec::new();

    loop {
        let state = statement.next();

        match state {
            Ok(sqlite::State::Row) => {
                let s = statement
                    .read::<String, usize>(0)
                    .expect("Row should exist");
                results.push(s);

                if results.len() >= num_results {
                    return Ok(results);
                }
            }
            Ok(sqlite::State::Done) => {
                break;
            }
            Err(_) => {
                return Err(DatabaseErr(
                    "An unexpected error occurred in collect_column_results".to_string(),
                ));
            }
        };
    }

    Ok(results)
}

pub fn all_tags_by_webhook_name(session: &Session, webhook: &str) -> Option<Vec<TagValue>> {
    let mut result: Vec<TagValue> = Vec::new();

    let query = format!(
        "SELECT {COL_WEBHOOK_TAG}, {COL_WEBHOOK_TAG_VALUE} FROM {TAB_TAGS} WHERE {COL_WEBHOOK_NAME}=:webhook"
    );
    let mut statement = session.connection.prepare(query).unwrap();

    statement.bind((":webhook", webhook)).unwrap();

    while let Ok(sqlite::State::Row) = statement.next() {
        let tag = statement
            .read::<String, usize>(0)
            .expect("Row exists, string data");
        let value = statement
            .read::<String, usize>(1)
            .expect("Row exists, string data");

        result.push(TagValue::new(&tag, &value));
    }

    if result.is_empty() {
        return None;
    }

    Some(result)
}

pub fn all_status_descriptors(session: &Session) -> Option<Vec<webhook::StatusDescriptor>> {
    let mut result = Vec::new();
    let query: String = format!(
        "
        SELECT
            {COL_WEBHOOK_NAME},
            {COL_WEBHOOK_URL},
            {COL_PATH},
            {COL_WEBHOOK_TYPE},
            {COL_PERIOD},
            {COL_LAST},
            {COL_MESSAGE_ID}
        FROM
            {TAB_WEBHOOKS}
        WHERE
            {COL_WEBHOOK_TYPE} = 'status'
        ORDER BY
            {COL_LAST}
        ASC;
        "
    );

    let mut statement = session
        .connection
        .prepare(query)
        .expect("Static query structure");

    while let Ok(sqlite::State::Row) = statement.next() {
        let name = statement
            .read::<String, _>(COL_WEBHOOK_NAME)
            .expect("Simple string read");
        let url = statement
            .read::<String, _>(COL_WEBHOOK_URL)
            .expect("Simple string read");
        let path = statement
            .read::<String, _>(COL_PATH)
            .expect("Simple string read");

        let period = statement
            .read::<i64, _>(COL_PERIOD)
            .expect("Simple string read");
        let last = statement
            .read::<String, _>(COL_LAST)
            .expect("Simple string read");
        let msg_id = statement
            .read::<String, _>(COL_MESSAGE_ID)
            .expect("Simple string read");

        let last_i64 = last.parse::<i64>().expect(errors::WEBHOOK_LAST);

        result.push(webhook::StatusDescriptor::new(
            name,
            url,
            path,
            period.into(),
            Some(last_i64),
            Some(msg_id),
        ))
    }

    if result.is_empty() {
        return None;
    }

    Some(result)
}

pub fn alert_descriptor(session: &Session, webhook: &str) -> Option<webhook::AlertDescriptor> {
    let query: String = format!(
        "
        SELECT
            {COL_WEBHOOK_NAME},
            {COL_WEBHOOK_URL},
            {COL_PATH}
        FROM
            {TAB_WEBHOOKS}
        WHERE
            {COL_WEBHOOK_TYPE} = 'alert'
            AND {COL_WEBHOOK_NAME} = :webhook
        ORDER BY
            {COL_LAST}
        ASC;
        "
    );

    let mut statement = session
        .connection
        .prepare(query)
        .expect("Static query input");
    statement
        .bind((":webhook", webhook))
        .expect("Simple string slice");

    let Ok(sqlite::State::Row) = statement.next() else {
        debug!("Could not find alert webhook '{webhook}'");
        return None;
    };

    let name = statement
        .read::<String, _>(COL_WEBHOOK_NAME)
        .expect("Simple string read");
    let url = statement
        .read::<String, _>(COL_WEBHOOK_URL)
        .expect("Simple string read");
    let path = statement
        .read::<String, _>(COL_PATH)
        .expect("Simple string read");

    Some(webhook::AlertDescriptor::new(name, url, path))
}

#[cfg(test)]
pub mod test {

    #[test]
    fn read_webhook_by_name() {
        // Assemble
        let server = crate::tests::utils::start_wesad_with_test_db(None);
        crate::tests::database::insert_test_webhook_no_url(server.get_inner());

        // Execute
        let guard = server.get_inner().wait_lock();
        let id = super::webhook_column(
            &guard,
            "astley",
            &super::WebhookColumns::Id,
            crate::webhook::WebhookType::Status,
        )
        .unwrap();

        // Assert
        assert_eq!(id, "1");
    }

    #[test]
    fn read_webhook_by_name_not_in_table() {
        // Assemble
        let server = crate::tests::utils::start_wesad_with_test_db(None);
        crate::tests::database::insert_test_webhook_no_url(server.get_inner());

        // Execute
        let guard = server.get_inner().wait_lock();
        let id = super::webhook_column(
            &guard,
            "caine",
            &super::WebhookColumns::Id,
            crate::webhook::WebhookType::Status,
        );
        // Assert
        assert!(id.is_none());
    }

    #[test]
    fn read_tag_id_by_name() {
        // Assemble
        let server = crate::tests::utils::start_wesad_with_test_db(None);
        crate::tests::database::insert_test_tags(server.get_inner());

        // Execute
        let guard = server.get_inner().wait_lock();
        let id = super::tag_value(&guard, "astley", "never").unwrap();

        // Assert
        assert_eq!(id, "gonna give you up");
    }

    #[test]
    fn read_tag_id_by_name_not_in_table() {
        // Assemble
        let server = crate::tests::utils::start_wesad_with_test_db(None);
        crate::tests::database::insert_test_tags(server.get_inner());

        // Execute
        let guard = server.get_inner().wait_lock();
        let result = super::tag_value(&guard, "meow", "book");

        // Assert
        assert!(result.is_none());
    }

    #[test]
    fn read_tag_value() {
        // Assemble
        let server = crate::tests::utils::start_wesad_with_test_db(None);
        crate::tests::database::insert_test_tags(server.get_inner());

        // Execute
        let guard = server.get_inner().wait_lock();
        let result = super::tag_value(&guard, "astley", "never").unwrap();

        // Assert
        assert_eq!(result, "gonna give you up");
    }
}
