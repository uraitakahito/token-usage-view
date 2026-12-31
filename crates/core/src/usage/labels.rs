//! セッションのラベルから、役割・課題・プロジェクトを読む決まり（セッションの相関図の筋と同じ決まり）。
//!
//! - **役割**（[`role`]）: ラベル `tpm.role`。無ければ名の決まり `<Key>-<役>.<番号>`（[`from_name`]）から。
//! - **課題**（[`subject`]）: ラベル `tpm.subject` → ラベル `tpm.key` の親（`CAPTURE-475.staff` → `CAPTURE-475`。[`parent_key`]）
//!   → 名の決まり、の順。ただし課題をまたぐ役割（[`AXIS_ROLES`]）と、人（kind が `human`）のセッションは課題を持たない。
//! - **プロジェクト**（[`project_name`]）: ラベル `tpm.project` の値は folder の path なので、見せる名は folder の終わりの名。
//!   終わりの名が 2 つの path で重なる時は、そのプロジェクトは path のまま見せる（[`project_names`]）。
//!
//! 空の値のラベルは、無いのと同じ。
use std::collections::{BTreeMap, BTreeSet};

use super::{PROJECT, ROLE, SUBJECT};

/// セッションの Key のラベル（課題の Key か、メンバーの Key `<課題>.<役>`）。
pub const KEY: &str = "tpm.key";

/// 課題をまたぐ役割（課題を持たない）。
pub const AXIS_ROLES: [&str; 4] = ["tpm", "director", "auditor", "devops-engineer"];

/// 名の決まりの役の略と、役割の名（ラベル `tpm.role` の値）。
const SHORT_ROLES: [(&str, &str); 7] = [
    ("swe", "software-engineer"),
    ("staff", "staff-engineer"),
    ("lead", "tech-lead"),
    ("sustaining", "sustaining-engineer"),
    ("devops", "devops-engineer"),
    ("audit", "auditor"),
    ("tpm", "tpm"),
];

fn label<'a>(labels: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    labels
        .get(key)
        .map(String::as_str)
        .filter(|value| !value.is_empty())
}

/// 役割の名。
pub fn role<'a>(name: &'a str, labels: &'a BTreeMap<String, String>) -> Option<&'a str> {
    label(labels, ROLE).or_else(|| from_name(name).1)
}

/// 課題の Key。`kind` はセッションの種類（castlist の `GetSession` の `kind`。分からなければ無い）。
pub fn subject<'a>(
    name: &'a str,
    labels: &'a BTreeMap<String, String>,
    kind: Option<&str>,
) -> Option<&'a str> {
    subject_from(name, labels, kind).map(|(key, _)| key)
}

/// [`subject`] と、それをラベルから取ったか（名から読んだ時は偽）。束ねる時に、ラベルの綴りを名の綴りより先に使う。
pub fn subject_from<'a>(
    name: &'a str,
    labels: &'a BTreeMap<String, String>,
    kind: Option<&str>,
) -> Option<(&'a str, bool)> {
    let across = role(name, labels).is_some_and(|role| AXIS_ROLES.contains(&role));
    if kind == Some("human") || across {
        return None;
    }
    label(labels, SUBJECT)
        .or_else(|| label(labels, KEY).map(parent_key))
        .map(|key| (key, true))
        .or_else(|| Some((from_name(name).0?, false)))
}

/// 課題の Key を束ねる鍵（大小をそろえる。名から読む `ai-118` とラベルの `AI-118` を 1 つにする）。
pub fn fold(key: &str) -> String {
    key.to_lowercase()
}

/// プロジェクトのラベルの値（path）。
pub fn project(labels: &BTreeMap<String, String>) -> Option<&str> {
    label(labels, PROJECT)
}

/// メンバーの Key（`t-abcd.staff`）を、課題の Key にする。`.` の後が英小文字・数字・`-` だけの時に切る。
pub fn parent_key(key: &str) -> &str {
    let mark = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    match key.rsplit_once('.') {
        Some((task, member))
            if !task.is_empty() && !member.is_empty() && member.chars().all(mark) =>
        {
            task
        }
        _ => key,
    }
}

/// 名の決まり `<Key>-<役>.<番号>` から、課題の Key と役割の名。`<役>.<番号>` なら、役割だけ。
pub fn from_name(name: &str) -> (Option<&str>, Option<&'static str>) {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let Some((head, _)) = name.rsplit_once('.').filter(|(_, n)| digits(n)) else {
        return (None, None);
    };
    let (key, short) = match head.rsplit_once('-') {
        Some((key, short)) if !key.is_empty() => (Some(key), short),
        _ => (None, head),
    };
    match SHORT_ROLES.iter().find(|(s, _)| *s == short) {
        Some((_, role)) => (key, Some(role)),
        None => (None, None),
    }
}

/// プロジェクトの path の、folder の終わりの名（`/work/projects/ai/` → `ai`）。
/// 終わりの名の無い path（`/` など）は、path のまま。
pub fn project_name(path: &str) -> &str {
    match path.trim_end_matches('/').rsplit('/').next() {
        Some(last) if !last.is_empty() => last,
        _ => path,
    }
}

/// プロジェクトの path ごとの見せる名。終わりの名が、ほかの path の終わりの名と重なるプロジェクトは、path のまま。
pub fn project_names<'a>(paths: impl IntoIterator<Item = &'a str>) -> BTreeMap<&'a str, &'a str> {
    let paths: BTreeSet<&str> = paths.into_iter().collect();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for path in &paths {
        *seen.entry(project_name(path)).or_default() += 1;
    }
    paths
        .into_iter()
        .map(|path| {
            let name = project_name(path);
            (path, if seen[name] > 1 { path } else { name })
        })
        .collect()
}

/// プロジェクトの引数 `wanted` が、path `path` のプロジェクトに当たるか。引数は、見せる名（終わりの名）か path。
/// 終わりの名が重なるプロジェクトは、終わりの名で、重なるプロジェクトがみな当たる
/// （画面の札は、重なるプロジェクトには path を渡す）。
pub fn project_matches(path: &str, wanted: &str) -> bool {
    path == wanted || project_name(path) == wanted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn 課題は_subject_key_の親_名の順で読む() {
        // 開発者のセッション（tpm.subject が無く、tpm.key が課題の Key）。
        let swe = labels(&[
            (KEY, "CAPTURE-475"),
            (PROJECT, "/work/projects/web-capture"),
            (ROLE, "software-engineer"),
        ]);
        assert_eq!(
            subject("capture-475-swe.1", &swe, None),
            Some("CAPTURE-475")
        );
        // メンバーの Key（`.staff`）は親に。tpm.subject が在ればそれを先に。
        let staff = labels(&[(KEY, "CAPTURE-475.staff"), (ROLE, "staff-engineer")]);
        assert_eq!(
            subject("capture-475-staff.1", &staff, None),
            Some("CAPTURE-475")
        );
        let both = labels(&[(SUBJECT, "AI-118"), (KEY, "CAPTURE-475.staff")]);
        assert_eq!(subject("x", &both, None), Some("AI-118"));
        // ラベルの無い古いセッションは、名から（役割も）。
        let none = labels(&[]);
        assert_eq!(subject("ai-99-swe.2", &none, None), Some("ai-99"));
        assert_eq!(role("ai-99-swe.2", &none), Some("software-engineer"));
        // 空の値は無いのと同じ。
        let empty = labels(&[(SUBJECT, ""), (KEY, "T-1")]);
        assert_eq!(subject("x", &empty, None), Some("T-1"));
        assert_eq!(subject("x", &none, None), None);
    }

    #[test]
    fn 課題をまたぐ役割と人のセッションは課題を持たない() {
        let tpm = labels(&[(KEY, "tpm/ai"), (ROLE, "tpm")]);
        assert_eq!(subject("tpm.1", &tpm, None), None);
        let devops = labels(&[(KEY, "devops")]);
        // 役割のラベルが無くても、名から devops-engineer と読む。
        assert_eq!(subject("devops.3", &devops, None), None);
        let human = labels(&[(SUBJECT, "AI-1")]);
        assert_eq!(subject("pm", &human, Some("human")), None);
        assert_eq!(subject("pm", &human, Some("ai")), Some("AI-1"));
    }

    #[test]
    fn メンバーの_key_の親() {
        assert_eq!(parent_key("t-abcd.staff"), "t-abcd");
        assert_eq!(parent_key("CAPTURE-475.staff"), "CAPTURE-475");
        assert_eq!(parent_key("tpm/ai"), "tpm/ai");
        assert_eq!(parent_key("v1.2.Final"), "v1.2.Final");
        assert_eq!(parent_key(".staff"), ".staff");
    }

    #[test]
    fn プロジェクトは_folder_の終わりの名で_重なれば_path() {
        assert_eq!(project_name("/work/projects/ai"), "ai");
        assert_eq!(project_name("/work/projects/"), "projects");
        assert_eq!(project_name("ai"), "ai");
        assert_eq!(project_name("/"), "/");
        let names = project_names([
            "/work/projects/ai",
            "/work/projects/web-capture",
            "/other/ai",
        ]);
        assert_eq!(names["/work/projects/web-capture"], "web-capture");
        assert_eq!(names["/work/projects/ai"], "/work/projects/ai");
        assert_eq!(names["/other/ai"], "/other/ai");
        assert!(project_matches("/work/projects/ai", "ai"));
        assert!(project_matches("/work/projects/ai", "/work/projects/ai"));
        assert!(!project_matches("/other/ai", "/work/projects/ai"));
        assert!(!project_matches("/work/projects/ai", "a"));
    }
}
