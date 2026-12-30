use super::*;
use crate::{database::WebhookColumns, tests::database};

pub fn webhook_target_by_column(
    service: &Arc<wesad::service::ServiceInner>,
    timeout_millis: u64,
    webhook: &str,
    column: WebhookColumns,
    target: &str,
) -> Option<String> {
    let timeout = tokio::time::Duration::from_millis(timeout_millis);

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let sleep = tokio::time::sleep(timeout);
        tokio::pin!(sleep);

        tokio::select! {
            _ = &mut sleep => {
                None
            }
            msg = database::check_for_webhook_column_loop(service, webhook, &column, target) => msg
        }
    })
}

pub fn tag_value(
    service: &Arc<wesad::service::ServiceInner>,
    timeout_millis: u64,
    webhook: &str,
    tag: &str,
) -> Option<String> {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let timeout = tokio::time::Duration::from_millis(timeout_millis);

    rt.block_on(async {
        let sleep = tokio::time::sleep(timeout);
        tokio::pin!(sleep);

        tokio::select! {
            _ = &mut sleep => {
                None
            }
            value = database::check_for_tag_value_loop(service, webhook, tag) => value
        }
    })
}
