use crate::{
    errors::Error::SqliteErr,
    webhook::{self, WebhookDescriptor},
};

use super::*;

impl webhook::WriteToWebhooks for webhook::StatusDescriptor {
    fn write_to_webhooks_table(&self, session: &super::Session) -> Result<(), errors::Error> {
        match read::webhook_id_by_name(session, self.get_name(), &self.get_type().to_string()) {
            Some(_) => init_update_status_webhook(&session.connection, self),
            None => init_add_status_webhook(&session.connection, self),
        }
    }
}

impl webhook::WriteToTags for webhook::StatusDescriptor {
    fn write_to_tags_table(
        &self,
        tags: &[String],
        session: &super::Session,
    ) -> Result<(), errors::Error> {
        for tag in tags {
            // If the tag is already in the db table, update it. Otherwise, add it.
            if let Some(_mytag) = read::tag_id_by_name(session, self.get_name(), tag) {
                debug!("Updating [{}]-[{}]", self.get_name(), tag);
                init_update_webhook_tag(&session.connection, self.get_name(), tag)?;
            } else {
                debug!("Creating [{}]-[{}]", self.get_name(), tag);
                init_add_webhook_tag(&session.connection, self.get_name(), tag)?;
            }
        }

        Ok(())
    }
}

impl webhook::WriteToWebhooks for webhook::AlertDescriptor {
    fn write_to_webhooks_table(&self, session: &super::Session) -> Result<(), errors::Error> {
        match read::webhook_id_by_name(session, self.get_name(), &self.get_type().to_string()) {
            Some(_) => init_update_alert_webhook(&session.connection, self),
            None => init_add_alert_webhook(&session.connection, self),
        }
    }
}

/// Removes all records that are orphaned from the db
pub(crate) fn drop_orphaned_values(session: &Session) -> Result<(), errors::Error> {
    drop_orphaned_values_from_table(&session.connection, TAB_WEBHOOKS)?;
    drop_orphaned_values_from_table(&session.connection, TAB_TAGS)?;

    Ok(())
}

pub(crate) fn update_webhook_tag(
    session: &Session,
    webhook: &str,
    tag: &str,
    value: &str,
) -> Result<(), errors::Error> {
    let query = format!(
        "
            UPDATE 
                {TAB_TAGS} 
            SET  
                {COL_WEBHOOK_TAG_VALUE} = :value
            WHERE 
                {COL_WEBHOOK_NAME}=:webhook 
                AND {COL_WEBHOOK_TAG}=:tag;
        "
    );

    let mut statement = session.connection.prepare(query).unwrap();

    statement
        .bind((":value", value))
        .expect("Simple string slice");
    statement
        .bind((":webhook", webhook))
        .expect("Simple string slice");
    statement.bind((":tag", tag)).expect("Simple string slice");

    let Ok(sqlite::State::Done) = statement.next() else {
        return Err(errors::Error::DatabaseErr(format!(
            "Failed to update webhook \"{webhook}\" with data \"{tag}\":\"{value}\""
        )));
    };

    Ok(())
}

pub(crate) fn update_webhook_msg_id(
    session: &Session,
    name: &str,
    msg_id: &str,
) -> Result<(), errors::Error> {
    let query = format!(
        "
            UPDATE 
                {TAB_WEBHOOKS} 
            SET  
                {COL_MESSAGE_ID} = :value
            WHERE 
                {COL_WEBHOOK_NAME}=:name 
        "
    );

    let mut statement = session.connection.prepare(query).unwrap();

    statement
        .bind::<&[(_, sqlite::Value)]>(&[(":value", msg_id.into()), (":name", name.into())])?;

    statement.next()?;

    Ok(())
}

pub(crate) fn update_webhook_last(
    session: &Session,
    name: &str,
    last: &str,
) -> Result<(), errors::Error> {
    let query = format!(
        "
            UPDATE 
                {TAB_WEBHOOKS} 
            SET  
                {COL_LAST} = :value
            WHERE 
                {COL_WEBHOOK_NAME}=:name 
        "
    );

    let mut statement = session.connection.prepare(query).unwrap();

    statement.bind::<&[(_, sqlite::Value)]>(&[(":value", last.into()), (":name", name.into())])?;

    statement.next()?;

    Ok(())
}

/// Called at initialization to set all the existing nodes in the db as
/// `orphaned=true` by default. When the configs are read, any values that are
/// still valid and required will have `orphaned=false` and remain in the tables
pub(super) fn set_all_orphaned(connection: &Connection, table: &str) -> Result<(), errors::Error> {
    let query = format!("UPDATE {} SET orphaned=:val", table);
    let mut statement = connection.prepare(query)?;

    statement.bind((":val", 1))?;
    statement.next()?;

    debug!("Table {} set all orphaned", table);
    Ok(())
}

/// Helper function for drop_orphaned_values() that removes all orphaned values
/// from a provided table.
fn drop_orphaned_values_from_table(
    connection: &Connection,
    table: &str,
) -> Result<(), errors::Error> {
    let query = format!("DELETE FROM {} WHERE orphaned = 1", table);
    let mut statement = connection.prepare(query)?;

    statement.next()?;

    debug!("Dropped orpaned values from {}", table);
    Ok(())
}

/// Helper function for set_webhook_parent(). Inserts the webhook as a new entry
///  in the table.
fn init_add_status_webhook(
    connection: &Connection,
    webhook: &webhook::StatusDescriptor,
) -> Result<(), errors::Error> {
    let query = format!(
        "
        INSERT INTO 
            {TAB_WEBHOOKS} 
        (
            {COL_WEBHOOK_NAME}, 
            {COL_WEBHOOK_URL}, 
            {COL_WEBHOOK_TYPE},
            {COL_PATH}, 
            {COL_PERIOD}, 
            {COL_ORPHANED}, 
            {COL_LAST}, 
            {COL_MESSAGE_ID}
        ) 
            VALUES (:name, :url, 'status', :path, :period, 0, 0, :msg_id)"
    );

    let mut statement = connection.prepare(query).unwrap();

    // Check if the incoming `msg_id` is valid, and if not, provide a dummy default
    let msg_id = match &webhook.get_msgid() {
        Some(msg) => msg,
        None => &"0".to_string(),
    };

    statement.bind::<&[(_, sqlite::Value)]>(&[
        (":name", webhook.get_name().as_str().into()),
        (":url", webhook.get_url().as_str().into()),
        (":path", webhook.get_path().as_str().into()),
        (":period", webhook.get_period().get().into()),
        (":msg_id", msg_id.as_str().into()),
    ])?;

    statement.next()?;

    Ok(())
}

/// Helper function for set_webhook_parent(). Updates the webhook instead of
/// inserting a new entry. Specifically avoids updating `msg_id`, since
/// presumably if the webhook already exists, it has already generated or
/// consumed a message id.
fn init_update_status_webhook(
    connection: &Connection,
    webhook: &webhook::StatusDescriptor,
) -> Result<(), errors::Error> {
    let query = format!(
        "
            UPDATE 
                {TAB_WEBHOOKS} 
            SET
                {COL_WEBHOOK_URL}=:url, 
                {COL_WEBHOOK_TYPE}='status',
                {COL_PATH}=:path,
                {COL_PERIOD}=:period, 
                {COL_ORPHANED}=0
            WHERE 
                {COL_WEBHOOK_NAME} = :name;
        "
    );

    let mut statement = connection.prepare(query).unwrap();

    statement.bind::<&[(_, sqlite::Value)]>(&[
        (":name", webhook.get_name().as_str().into()),
        (":url", webhook.get_url().as_str().into()),
        (":path", webhook.get_path().as_str().into()),
        (":period", webhook.get_period().get().into()),
    ])?;

    statement.next()?;

    Ok(())
}

/// Helper function for set_webhook_parent(). Inserts the webhook as a new entry
///  in the table.
fn init_add_alert_webhook(
    connection: &Connection,
    webhook: &webhook::AlertDescriptor,
) -> Result<(), errors::Error> {
    let query = format!(
        "INSERT INTO 
            {TAB_WEBHOOKS} ({COL_WEBHOOK_NAME}, {COL_WEBHOOK_URL}, {COL_WEBHOOK_TYPE},
            {COL_PATH}, {COL_PERIOD}, {COL_ORPHANED}, {COL_LAST}, {COL_MESSAGE_ID}) 
            VALUES (:name, :url, 'alert', :path, 0, 0, 0, 0)"
    );

    let mut statement = connection.prepare(query).unwrap();

    statement.bind::<&[(_, sqlite::Value)]>(&[
        (":name", webhook.get_name().as_str().into()),
        (":url", webhook.get_url().as_str().into()),
        (":path", webhook.get_path().as_str().into()),
    ])?;

    statement.next()?;

    Ok(())
}

/// Helper function for set_webhook_parent(). Updates the webhook instead of
/// inserting a new entry. Specifically avoids updating `msg_id`, since
/// presumably if the webhook already exists, it has already generated or
/// consumed a message id.
fn init_update_alert_webhook(
    connection: &Connection,
    webhook: &webhook::AlertDescriptor,
) -> Result<(), errors::Error> {
    let query = format!(
        "
            UPDATE 
                {TAB_WEBHOOKS} 
            SET
                {COL_WEBHOOK_URL}=:url, 
                {COL_WEBHOOK_TYPE}='alert',
                {COL_PATH}=:path,
                {COL_ORPHANED}=0
            WHERE 
                {COL_WEBHOOK_NAME} = :name;
        "
    );

    let mut statement = connection.prepare(query).unwrap();

    statement.bind::<&[(_, sqlite::Value)]>(&[
        (":name", webhook.get_name().as_str().into()),
        (":url", webhook.get_url().as_str().into()),
        (":path", webhook.get_path().as_str().into()),
    ])?;

    statement.next()?;

    Ok(())
}

/// Helper function for set_webhook_tag(). Updates the tag instead of inserting
/// a new entry.
fn init_update_webhook_tag(
    connection: &Connection,
    name: &str,
    tag: &str,
) -> Result<(), errors::Error> {
    let query = format!(
        "
            UPDATE 
                {TAB_TAGS} 
            SET  
                {COL_ORPHANED}=0
            WHERE 
                {COL_WEBHOOK_NAME}=:name 
                AND {COL_WEBHOOK_TAG}=:tag;
        "
    );

    let mut statement = connection.prepare(query).unwrap();

    statement.bind::<&[(_, sqlite::Value)]>(&[(":name", name.into()), (":tag", tag.into())])?;

    statement.next()?;

    Ok(())
}

/// Helper function for set_webhook_tag(). Inserts the tag as a new entry in the
/// table.
fn init_add_webhook_tag(
    connection: &Connection,
    name: &str,
    tag: &str,
) -> Result<(), errors::Error> {
    let query = format!("INSERT INTO 
            {TAB_TAGS} ({COL_WEBHOOK_NAME}, {COL_WEBHOOK_TAG}, {COL_WEBHOOK_TAG_VALUE}, {COL_ORPHANED}) 
            VALUES (:name, :tag, '*empty*' , 0)");

    let mut statement = connection.prepare(query).unwrap();

    statement.bind::<&[(_, sqlite::Value)]>(&[(":name", name.into()), (":tag", tag.into())])?;

    statement.next().unwrap();

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::tests;

    #[test]
    fn write_update_to_tag() {
        let server = tests::utils::start_wesad_with_test_db(None);

        tests::database::insert_test_tags(server.get_inner());

        let service = server.get_inner().wait_lock();
        super::update_webhook_tag(&service, "astley", "never", "gonna give you up").unwrap();
        drop(service);

        let value = tests::timeouts::tag_value(server.get_inner(), 5000, "astley", "never");
        assert!(value.is_some());
        assert_eq!(value.unwrap(), "gonna give you up");
    }

    #[test]
    #[should_panic]
    fn write_update_to_tag_not_in_table() {
        let server = tests::utils::start_wesad_with_test_db(None);

        tests::database::insert_test_tags(server.get_inner());

        let service = server.get_inner().wait_lock();
        super::update_webhook_tag(&service, "jax", "as", "maid").unwrap();
        drop(service);

        // Should time out and return None
        let value = tests::timeouts::tag_value(server.get_inner(), 5000, "jax", "in");
        assert!(value.is_some());
    }
}
