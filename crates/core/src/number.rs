//! 数の字（どの言語でも同じ形）。額は 100 万分の 1 ドルで受ける。

/// 3 桁ごとに区切る（`12,345`）。
pub fn count(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    if n < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 額をドルの小数 2 桁にする（`$1,234.56`。四捨五入）。
pub fn dollars(micro: i64) -> String {
    let cents = micro.max(0).saturating_add(5_000) / 10_000;
    format!("${}.{:02}", count(cents / 100), cents % 100)
}

/// トークンの数を短く（`999`・`12.3 K`・`41.2 M`・`1.5 B`。小数 1 桁は四捨五入）。
pub fn tokens(n: i64) -> String {
    let n = n.max(0);
    for (unit, size) in [("B", 1_000_000_000), ("M", 1_000_000), ("K", 1_000)] {
        if n >= size {
            // 10 分の 1 の単位で丸める。
            let tenths = (i128::from(n) * 10 + i128::from(size) / 2) / i128::from(size);
            return format!(
                "{}.{} {unit}",
                count(i64::try_from(tenths / 10).unwrap_or(i64::MAX)),
                tenths % 10
            );
        }
    }
    n.to_string()
}

/// 割合（0〜1）を % の小数 1 桁に（`88.4 %`）。
pub fn percent(share: f64) -> String {
    format!("{:.1} %", share * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 数は_3_桁ごとに区切り_額は小数_2_桁に丸める() {
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1_000), "1,000");
        assert_eq!(count(-1_234_567), "-1,234,567");
        assert_eq!(dollars(1_000_000), "$1.00");
        assert_eq!(dollars(1_234_565_000), "$1,234.57");
        assert_eq!(dollars(4_999), "$0.00");
        assert_eq!(dollars(-5), "$0.00");
        assert_eq!(tokens(999), "999");
        assert_eq!(tokens(12_345), "12.3 K");
        assert_eq!(tokens(41_249_999), "41.2 M");
        assert_eq!(tokens(1_550_000_000), "1.6 B");
        assert_eq!(percent(0.884), "88.4 %");
    }
}
