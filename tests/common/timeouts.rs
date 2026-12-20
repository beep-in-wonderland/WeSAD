use super::*;
use crate::common::database;

#[allow(clippy::needless_return)]
pub fn new_message_id(
    service: &Arc<wesad::service::ServiceInner>,
    timeout: tokio::time::Duration,
) -> String {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let sleep = tokio::time::sleep(timeout);
        tokio::pin!(sleep);

        tokio::select! {
            _ = &mut sleep => {
                panic!("Message id timed out after 5sec");
            }
            msg = database::check_for_new_msg_id(service) => return msg
        };
    })
}

#[allow(clippy::needless_return)]
pub fn tag_value(
    service: &Arc<wesad::service::ServiceInner>,
    timeout: tokio::time::Duration,
    webhook: &str,
    tag: &str,
) -> String {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let sleep = tokio::time::sleep(timeout);
        tokio::pin!(sleep);

        tokio::select! {
            _ = &mut sleep => {
                panic!("Message id timed out after 5sec");
            }
            value = database::check_for_tag_value(service, webhook, tag) => return value
        };
    })
}
