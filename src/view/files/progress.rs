//! A byte count alone cannot prove the receiver verified and saved the file.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Active,
    Cancelling,
    Finished,
    Unknown,
}

pub(super) fn unknown() -> (Phase, String) {
    (
        Phase::Unknown,
        "无法确认结果，请先向接收方核实。停止跟踪不会取消发送。".into(),
    )
}

pub(super) fn read(raw: &str) -> (Phase, String) {
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return unknown();
    };
    let (Some(done), Some(total)) = (value["acknowledged"].as_u64(), value["total"].as_u64())
    else {
        return unknown();
    };
    if done > total {
        return unknown();
    }
    let (phase, label) = match value["state"].as_str() {
        Some("queued") => (Phase::Active, "已排队"),
        Some("transferring") if done == 0 => (Phase::Active, "等待接收方确认或开始传输"),
        Some("transferring") if done == total => (Phase::Active, "等待接收方校验和保存"),
        Some("transferring") => (Phase::Active, "正在发送"),
        Some("cancelling") => (Phase::Cancelling, "正在取消"),
        Some("completed") if done == total => (Phase::Finished, "已送达"),
        Some("unconfirmed") if done == total => (
            Phase::Finished,
            "未确认送达，请先核对对方收件箱，避免重复发送",
        ),
        Some("cancelled") => (Phase::Finished, "已取消或被拒收"),
        Some("failed") => (Phase::Finished, "发送失败，请向接收方核实"),
        _ => return unknown(),
    };
    (phase, format!("{label} · {done} / {total} 字节"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_consistent_completion_confirms_delivery() {
        let status = |state: &str, done, total| {
            read(
                &serde_json::json!({"state": state, "acknowledged":done, "total":total})
                    .to_string(),
            )
        };
        for size in [0, 42] {
            assert_eq!(status("transferring", size, size).0, Phase::Active);
            assert_eq!(status("cancelling", size, size).0, Phase::Cancelling);
            assert!(status("completed", size, size).1.contains("已送达"));
            assert!(!status("failed", size, size).1.contains("已送达"));
            let (phase, message) = status("unconfirmed", size, size);
            assert_eq!(phase, Phase::Finished);
            assert!(message.contains("未确认送达") && message.contains("收件箱"));
        }
        assert_eq!(read("{}").0, Phase::Unknown);
        assert_eq!(status("completed", 1, 2).0, Phase::Unknown);
        assert_eq!(status("unconfirmed", 1, 2).0, Phase::Unknown);
        assert_eq!(status("queued", 2, 1).0, Phase::Unknown);
        assert_eq!(status("unexpected", 1, 1).0, Phase::Unknown);
    }
}
