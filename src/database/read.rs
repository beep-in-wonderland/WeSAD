use crate::HashMap;
use crate::webhook;

use super::*;

pub fn webhook_by_name(session: &Session, name: &str, webhook_type: &str) -> Option<usize> {
    let query = format!(
        "SELECT id FROM {TAB_WEBHOOKS} WHERE {COL_WEBHOOK_NAME}=:name AND {COL_WEBHOOK_TYPE}=:webhook_type LIMIT 1"
    );
    let mut statement = session.connection.prepare(query).unwrap();

    statement.bind((":name", name)).unwrap();
    statement.bind((":webhook_type", webhook_type));
    statement.next().expect("Single execution query");
    statement
        .read::<String, usize>(0)
        .map_or(None, |s| Some(s.parse::<usize>().unwrap()))
}

pub fn tag_by_name(session: &Session, name: &str, tag: &str) -> Option<String> {
    let query = format!(
        "SELECT id FROM {TAB_TAGS} WHERE {COL_WEBHOOK_NAME}=? AND {COL_WEBHOOK_TAG}=? LIMIT 1"
    );
    let mut statement = session.connection.prepare(query).unwrap();

    statement.bind((1, name)).unwrap();
    statement.bind((2, tag)).unwrap();
    statement.next().unwrap();
    statement
        .read::<String, usize>(0)
        .map_or(None, |s| Some(s.parse::<String>().unwrap()))
}

pub fn all_tags_by_webhook_name(
    session: &Session,
    name: &str,
) -> Result<HashMap<String, String>, errors::Error> {
    let mut result: HashMap<String, String> = HashMap::new();

    let query = format!(
        "SELECT {COL_WEBHOOK_TAG}, {COL_WEBHOOK_TAG_VALUE} FROM {TAB_TAGS} WHERE {COL_WEBHOOK_NAME}=?"
    );
    let mut statement = session.connection.prepare(query).unwrap();

    statement.bind((1, name)).unwrap();

    while let sqlite::State::Row = statement.next()? {
        let k = statement.read::<String, usize>(0)?;
        let v = statement.read::<String, usize>(1)?;

        result.insert(k, v);
    }

    Ok(result)
}

pub fn status_webhooks(session: &Session) -> Result<Vec<webhook::StatusDescriptor>, errors::Error> {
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
        AND
            {COL_WEBHOOK_URL} != ':test:'
        ORDER BY
            {COL_LAST}
        ASC;
        "
    );

    let mut statement = session.connection.prepare(query)?;

    while let sqlite::State::Row = statement.next()? {
        let name = statement.read::<String, _>(COL_WEBHOOK_NAME)?;
        let url = statement.read::<String, _>(COL_WEBHOOK_URL)?;
        let path = statement.read::<String, _>(COL_PATH)?;

        let period = statement.read::<i64, _>(COL_PERIOD)?;
        let last = statement.read::<String, _>(COL_LAST)?;
        let msg_id = statement.read::<String, _>(COL_MESSAGE_ID)?;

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

    Ok(result)
}

pub fn alert_webhook(
    session: &Session,
    name: &str,
) -> Result<webhook::AlertDescriptor, errors::Error> {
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
            AND {COL_WEBHOOK_NAME} = :name
        ORDER BY
            {COL_LAST}
        ASC;
        "
    );

    let mut statement = session.connection.prepare(query)?;
    statement.bind((":name", name))?;
    statement.next().expect("Single execution query");

    let name = statement.read::<String, _>(COL_WEBHOOK_NAME)?;
    let url = statement.read::<String, _>(COL_WEBHOOK_URL)?;
    let path = statement.read::<String, _>(COL_PATH)?;

    Ok(webhook::AlertDescriptor::new(name, url, path))
}

// Debugging tool
pub(crate) fn print_all_tags(session: &Session) -> Result<(), errors::Error> {
    let query = format!(
        "
        SELECT
            {COL_WEBHOOK_NAME},
            {COL_WEBHOOK_TAG},
            {COL_WEBHOOK_TAG_VALUE},
            {COL_ORPHANED}
        FROM
            {TAB_TAGS};
        "
    );

    let mut statement = session.connection.prepare(query)?;

    while let sqlite::State::Row = statement.next()? {
        let webhook = statement.read::<String, _>(COL_WEBHOOK_NAME)?;
        let tag = statement.read::<String, _>(COL_WEBHOOK_TAG)?;
        let value = statement.read::<String, _>(COL_WEBHOOK_TAG_VALUE)?;
        let orphan = statement.read::<String, _>(COL_ORPHANED)?;

        debug!("{} - {} - {} - {}", webhook, tag, value, orphan);
    }

    Ok(())
}
