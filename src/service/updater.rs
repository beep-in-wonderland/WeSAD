use super::*;

use crate::database::TagValue;
use crate::errors::Error::HttpErr;
use crate::webhook::WebhookDescriptor;

use json::{self};
use reqwest;

use std::ops::Not;
use std::thread;

const URI_FLAGS_COMPONENT: &str = "with_components=true";
const URI_FLAGS_WAIT: &str = "wait=true";
const MIN_WAIT_TIME: i64 = 1000; // In milliseconds

/// Spawns a thread which continuously updates status type webhooks with session
///  db values
pub fn run(service: Arc<ServiceInner>) -> Result<ThreadHandle, errors::Error> {
    Ok(ThreadHandle::Updater(thread::spawn(move || {
        update_loop(service)
    })))
}

/// Main loop for the updater thread. This function is responsible for
/// periodically pulling current tags from the database and POSTing to all
/// configured webhooks.
/// Each iteration, the loop will:
///     1. Fetch and iterate over all `status` type webhooks
///     2. Send due webhook updates, and update the `last` field for each status
///     3. Keep track of the shortest time until the *next* webhook execution
///     4. Once all webhooks have run, sleep until the next scheduled webhook
fn update_loop(service: Arc<ServiceInner>) -> Result<(), errors::Error> {
    let mut sleep_target_timestamp;
    let mut next_millis: i64;
    let mut now_millis: i64;
    let mut sleep_duration_millis: u64 = MIN_WAIT_TIME as u64;

    // Create a tokio async runtime for sending multiple HTTP requests
    let rt = tokio::runtime::Runtime::new().unwrap();

    loop {
        // Putting the thread to sleep at the top is an unfortunate requirement
        // to simplify the `continue` logic for the service at the cost of some
        // startup performance. This mostly affects timing for tests.
        debug!(
            "Putting updater thread to sleep for {} seconds",
            &sleep_duration_millis / 1000
        );
        thread::sleep(std::time::Duration::from_millis(sleep_duration_millis));

        debug!("Starting updater loop iteration");

        let webhooks_result = database::read::all_status_descriptors(&service.wait_lock());

        if webhooks_result.is_none() {
            continue;
        }

        let webhooks = webhooks_result.expect("Just checked");

        if webhooks.is_empty() {
            continue;
        }

        now_millis = chrono::Utc::now().timestamp_millis();
        sleep_target_timestamp = 1 << 60; // A big number to start with

        // TODO
        // The current below loop does not properly implement async, and each
        // call to the process_webhook_update function will block on the current
        // iteration of the for-loop.
        //
        // Need to rewrite the process_webhook_update as an async function,
        // gather all the futures in a temp vector, and only after sending all
        // the http requests I need to .await and process all the futures in a
        // separate for loop.
        //
        // In order to do this, I probably also need to move the for loops into
        // their own async function so that I can use .await

        for webhook in webhooks {
            match process_webhook_update(&rt, &now_millis, &service, &webhook) {
                Ok(t) => next_millis = t,
                Err(e) => {
                    error!(
                        "Webhook update for {} failed with error: {}",
                        webhook.get_name(),
                        e
                    );
                    next_millis = now_millis + MIN_WAIT_TIME;
                }
            };
            // Check if the next execution of the webhook is the soonest
            if next_millis < sleep_target_timestamp {
                sleep_target_timestamp = next_millis;
                sleep_duration_millis = (sleep_target_timestamp - now_millis)
                    .clamp(MIN_WAIT_TIME, i64::MAX / 2 - 1)
                    as u64;
                debug!(
                    "New shortest sleep target for update loop: {}",
                    &sleep_duration_millis / 1000
                )
            }
        }
    }
}

fn process_webhook_update(
    rt: &tokio::runtime::Runtime,
    now_millis: &i64,
    service: &Arc<ServiceInner>,
    webhook: &webhook::StatusDescriptor,
) -> Result<i64, errors::Error> {
    if webhook.get_last().is_none() {
        unreachable!("{}", errors::WEBHOOK_LAST);
    }

    if webhook.should_update(now_millis).not() {
        // If no update occurred, use the last execution from the webhook status
        return Ok(webhook.get_period().get() + webhook.get_last().expect(errors::WEBHOOK_LAST));
    }

    let msg_id = rt
        .block_on(http_send_webhook_status_update(service, webhook))
        // If the update fails, we should log it and skip this iteration.
        .unwrap_or_else(|e| {
            error!(
                "Webhook update for {} failed with error: {}",
                webhook.get_name(),
                e
            );
            None
        });

    if let Some(ref id) = msg_id {
        // If a new msg_id was returned, update it in the database
        database::write::update_webhook_msg_id(&service.wait_lock(), webhook.get_name(), id)
            .unwrap();
    }

    // Update the last execution of the webhook to the current timestamp in
    // milliseconds
    database::write::update_webhook_last(
        &service.wait_lock(),
        webhook.get_name(),
        &now_millis.to_string(),
    )
    .unwrap();

    // Since we just executed, webhook.last is now stale. Use now_millis instead
    //  for finding next execution time
    Ok(webhook.get_period().get() + *now_millis)
}

/// Updates the webhook in `status` based on the `{status.name}.tags` template,
/// using current tag values from the database. This function will also check
/// for existing message_id from the database, and verify it with a GET to the
/// webhook before sending the PATCH. If the GET returns unsuccessfully, it will
/// instead send a new webhook message via POST.
async fn http_send_webhook_status_update(
    service: &Arc<ServiceInner>,
    status: &webhook::StatusDescriptor,
) -> Result<Option<String>, errors::Error> {
    // Open the .tags webhook file as a mutable string
    let mut content = if status.get_path() == ":test:" {
        debug!("POST body from testing hard-code");
        json::object! {
            "never":"gonna give you up"
        }
        .dump()
    } else {
        debug!("POST body from .tags file");
        io::open_as_string(status.get_path(), status.get_name(), ".tags")?
    };

    debug!(
        "Status update for:
        Webook: {}
        URL: {}",
        status.get_name(),
        status.get_url()
    );

    // Update the contents of the string in-place using current database values.
    update_content_string(service, &mut content, status.get_name())?;

    if status.get_msgid().is_none() {
        // No existing message id, so we should send a new message rather than
        // patch an existing one
        let msg_id = http_post_new_webhook(status, &content).await?;
        return Ok(msg_id);
    } else {
        // There is a message id in the table. We should check it's valid before
        //  proceeding.
        if http_check_webhook_message_exists(status).await? {
            // The message id is valid, proceed with a regular patch
            http_patch_existing_webhook(status, &content).await?;
        } else {
            // Invalid message id, so we should send a new message
            let msg_id = http_post_new_webhook(status, &content).await?;
            return Ok(msg_id);
        }
    };

    Ok(None)
}

/// Performs in-place update of the provided `content` String using current tag
/// values from the database. The webhook `name` is used as a key to retrieve
/// all tags and their values.
fn update_content_string(
    service: &Arc<ServiceInner>,
    content: &mut String,
    name: &str,
) -> Result<(), errors::Error> {
    let tag_map = database::read::all_tags_by_webhook_name(&service.wait_lock(), name);

    if tag_map.is_none() {
        return Ok(());
    }

    do_tag_replacements(tag_map.expect("None was checked above"), content);
    Ok(())
}

/// Performs in-place replacement of values in `content` by searching for
/// instances of `"$$key$$"` and replacing it with `"value"` for all
/// `"key" : "value"` pairs in `map`.
pub(super) fn do_tag_replacements(map: Vec<TagValue>, content: &mut String) {
    let mut temp: String = content.clone();

    for tag_value in map {
        temp = temp.replace(&format!("$${}$$", tag_value.tag), &tag_value.value);
    }

    content.clone_from(&temp);
}

pub(super) async fn http_post_new_webhook<T, S>(
    descriptor: &T,
    content: S,
) -> Result<Option<String>, errors::Error>
where
    T: webhook::WebhookDescriptor,
    S: AsRef<str>,
{
    let uri = format!(
        "{}?{}&{}",
        descriptor.get_url(),
        URI_FLAGS_COMPONENT,
        URI_FLAGS_WAIT
    );

    let client = reqwest::Client::new();

    let request = client
        .post(&uri)
        .header("Content-Type", "application/json")
        .body(String::from(content.as_ref()))
        .send();

    info!("POST sent for {}, url: {}", descriptor.get_name(), uri);

    let response = request.await?;

    // If the request failed, log the error and return
    if response.status() != reqwest::StatusCode::OK {
        error!("POST failed with code: {}", response.status().as_u16());
        return Ok(None);
    }

    match descriptor.get_type() {
        webhook::WebhookType::Alert => Ok(None),
        webhook::WebhookType::Status => Ok(Some(http_post_get_msg_id(response).await?)),
    }
}

async fn http_post_get_msg_id(request: reqwest::Response) -> Result<String, errors::Error> {
    let message = json::parse(&request.text().await?.to_string())?;
    Ok(message["id"].to_string())
}

async fn http_patch_existing_webhook(
    status: &webhook::StatusDescriptor,
    content: &str,
) -> Result<(), errors::Error> {
    let msg_id = status.get_msgid().as_ref().expect(
        "msg_id should have validated in calling function \
            http_send_webhook_update.",
    );

    let uri = format!(
        "{}/messages/{}?{}&{}",
        status.get_url(),
        msg_id,
        URI_FLAGS_COMPONENT,
        URI_FLAGS_WAIT
    );

    let client = reqwest::Client::new();

    let request = client
        .patch(uri)
        .header("Content-Type", "application/json")
        .body(String::from(content))
        .send()
        .await?;

    info!("PATCH sent for {}", status.get_name());

    match request.status() {
        reqwest::StatusCode::OK => Ok(()),
        _ => Err(HttpErr(format!(
            "PATCH failed with code: {} - {}",
            request.status().as_u16(),
            request.text().await.unwrap()
        ))),
    }
}

async fn http_check_webhook_message_exists(
    status: &webhook::StatusDescriptor,
) -> Result<bool, errors::Error> {
    let msg_id = status
        .get_msgid()
        .as_ref()
        .expect("msg_id should have validated in calling function http_send_webhook_update.");

    let uri = format!(
        "{}/messages/{}?{}&{}",
        status.get_url(),
        msg_id,
        URI_FLAGS_COMPONENT,
        URI_FLAGS_WAIT
    );

    let client = reqwest::Client::new();

    let request = client
        .get(uri)
        .header("Content-Type", "application/json")
        .send()
        .await?;

    debug!(
        "GET sent for {}, url: {}",
        status.get_name(),
        status.get_url()
    );

    match request.status() {
        reqwest::StatusCode::OK => {
            debug!("Valid message id for {}", status.get_name());
            Ok(true)
        }
        status => {
            debug!(
                "GET failed with status code {}. Sending new message.",
                status
            );
            Ok(false)
        }
    }
}
