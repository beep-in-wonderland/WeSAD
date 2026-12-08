use crate::HashMap;
use crate::webhook;

use super::*;

pub fn webhook_by_name(session: &Session, name: &String) -> Option<usize> {
    let query: &str = "SELECT id FROM webhooks WHERE webhook=:name LIMIT 1";
    let mut statement = session.connection.prepare(query).unwrap();

    statement.bind((":name", name.as_str())).unwrap();
    statement.next().expect("Single execution query");
    statement
        .read::<String, usize>(0)
        .map_or(None, |s| Some(s.parse::<usize>().unwrap()))
}

pub fn tag_by_name(session: &Session, name: &String, tag: &String) -> Option<String> {
    let query: &str = "SELECT id FROM tags WHERE webhook=? AND tag=? LIMIT 1";
    let mut statement = session.connection.prepare(query).unwrap();

    statement.bind((1, name.as_str())).unwrap();
    statement.bind((2, tag.as_str())).unwrap();
    statement.next().unwrap();
    statement
        .read::<String, usize>(0)
        .map_or(None, |s| Some(s.parse::<String>().unwrap()))
}

pub fn all_tags_by_webhook_name(
    session: &Session,
    name: &String,
) -> Result<HashMap<String, String>, errors::Error> {
    let mut result: HashMap<String, String> = HashMap::new();

    let query = format!(
        "SELECT {COL_WEBHOOK_TAG}, {COL_WEBHOOK_TAG_VALUE} FROM {TAB_TAGS} WHERE {COL_WEBHOOK_NAME}=?"
    );
    let mut statement = session.connection.prepare(query).unwrap();

    statement.bind((1, name.as_str())).unwrap();

    while let sqlite::State::Row = statement.next()? {
        let k = statement.read::<String, usize>(0)?;
        let v = statement.read::<String, usize>(1)?;

        result.insert(k, v);
    }

    Ok(result)
}

pub fn status_webhooks(session: &Session) 
-> Result<Vec<webhook::StatusDescriptor>, errors::Error> {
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

    let mut statement = session.connection.prepare(query)?;

    while let sqlite::State::Row = statement.next()? {
        let name = statement.read::<String, _>(COL_WEBHOOK_NAME)?;
        let url = statement.read::<String, _>(COL_WEBHOOK_URL)?;
        let path = statement.read::<String, _>(COL_PATH)?;

        let period = statement.read::<i64, _>(COL_PERIOD)?;
        let last = statement.read::<String, _>(COL_LAST)?;
        let msg_id = statement.read::<String, _>(COL_MESSAGE_ID)?;

        let last_i64 = last.parse::<i64>().expect(errors::WEBHOOK_LAST);
        
        result.push(webhook::StatusDescriptor {
            name,
            url,
            path,
            period: period.into(),
            last: Some(last_i64),
            msg_id: Some(msg_id),
        })
    }

    Ok(result)
}

pub fn alert_webhook(session: &Session, name: &String) 
-> Result<webhook::AlertDescriptor, errors::Error> {
    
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
    statement.bind((":name", name.as_str()))?;
    statement.next().expect("Single execution query");
    
    let name = statement.read::<String, _>(COL_WEBHOOK_NAME)?;
    let url = statement.read::<String, _>(COL_WEBHOOK_URL)?;
    let path = statement.read::<String, _>(COL_PATH)?;

    Ok(webhook::AlertDescriptor {
        name,
        url,
        path,
    })

}

// Debugging tool
pub(crate) fn print_all_tags(session: &Session) -> Result<(), errors::Error> {
    let query = format!("
        SELECT
            {COL_WEBHOOK_NAME},
            {COL_WEBHOOK_TAG},
            {COL_WEBHOOK_TAG_VALUE},
            {COL_ORPHANED}
        FROM
            {TAB_TAGS};
        ");

    let mut statement = session.connection.prepare(query)?;
    
    while let sqlite::State::Row = statement.next()? {
        
        let webhook = statement.read::<String, _>(COL_WEBHOOK_NAME)?;
        let tag = statement.read::<String, _>(COL_WEBHOOK_TAG)?;
        let value = statement.read::<String, _>(COL_WEBHOOK_TAG_VALUE)?;
        let orphan = statement.read::<String, _>(COL_ORPHANED)?;

        debug!("{} - {} - {} - {}", 
            webhook,
            tag,
            value,
            orphan);
    };
    
    Ok(())
}

