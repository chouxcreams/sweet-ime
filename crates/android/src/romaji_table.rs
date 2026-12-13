//! Settings for the same romaji.tsv that the keyboard reloads on input start.

use sweet_engine::{
    paths,
    romaji::{self, Rule},
    text_file,
};

pub(super) fn load() -> Result<Vec<Rule>, &'static str> {
    paths::load_romaji_rules()
        .map(|rules| rules.unwrap_or_else(romaji::default_rules))
        .map_err(|_| "ローマ字テーブルを読み込めませんでした")
}

pub(super) fn update(index: i32, original: &str, rule: Option<Rule>) -> Result<(), &'static str> {
    let mut rules = load()?;
    edit(&mut rules, index, original, rule)?;
    paths::save_romaji_rules(&rules).map_err(|_| "ローマ字テーブルを保存できませんでした")
}

/// The index is in the unfiltered table. Keep duplicate inputs in order:
/// the last matching row wins.
fn edit(
    rules: &mut Vec<Rule>,
    index: i32,
    original: &str,
    rule: Option<Rule>,
) -> Result<(), &'static str> {
    if let Some(reason) = rule.as_ref().and_then(romaji::validate_rule) {
        return Err(reason);
    }
    if index == -1 {
        rules.push(rule.ok_or("追加する行がありません")?);
        return Ok(());
    }
    let i = index as usize;
    let Some(row) = rules.get_mut(i) else {
        return Err("指定した行が見つかりません");
    };
    if romaji::format_rules(std::slice::from_ref(row)).strip_suffix('\n') != Some(original) {
        return Err("表が変更されました。画面を開き直してください");
    }
    if let Some(rule) = rule {
        *row = rule;
    } else if rules.len() == 1 {
        return Err("表には少なくとも 1 行必要です");
    } else {
        rules.remove(i);
    }
    Ok(())
}

fn parse_import(bytes: &[u8]) -> Result<(Vec<Rule>, usize), &'static str> {
    if bytes.len() as u64 > romaji::MAX_TABLE_BYTES {
        return Err("1 MiB 以下のファイルを選んでください");
    }
    let text = text_file::decode_text(bytes).map_err(|_| "文字コードを確認してください")?;
    let (rules, skipped) = romaji::parse_rules_counted(&text);
    if rules.is_empty() {
        return Err("ローマ字の行が見つかりませんでした");
    }
    Ok((rules, skipped))
}

pub(super) fn import(bytes: &[u8]) -> Result<String, &'static str> {
    let (rules, skipped) = parse_import(bytes)?;
    paths::save_romaji_rules(&rules).map_err(|_| "ローマ字テーブルを保存できませんでした")?;
    let mut message = format!("{} 行を読み込みました。", rules.len());
    if skipped > 0 {
        message.push_str(&format!("無効な {skipped} 行は読み飛ばしました。"));
    }
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_preserves_order_and_next_input() {
        let mut rules = romaji::default_rules();
        let index = rules.len() as i32;
        edit(&mut rules, -1, "", Some(Rule::new("tt", "っ", "k"))).unwrap();
        assert_eq!(romaji::Table::new(&rules).to_hiragana("tta"), "っか");
        edit(
            &mut rules,
            index,
            "tt\tっ\tk",
            Some(Rule::new("tt", "っ", "s")),
        )
        .unwrap();
        assert_eq!(romaji::Table::new(&rules).to_hiragana("tta"), "っさ");
        edit(&mut rules, index, "tt\tっ\ts", None).unwrap();
        assert_eq!(rules, romaji::default_rules());
    }

    #[test]
    fn rejects_stale_or_invalid_edits_and_deleting_the_last_row() {
        let mut rules = vec![Rule::new("ka", "か", "")];
        assert!(edit(&mut rules, 0, "ka\tか", None).is_err());
        assert!(edit(&mut rules, 0, "ka\tき", Some(Rule::new("ka", "く", ""))).is_err());
        assert!(edit(&mut rules, -1, "", Some(Rule::new("", "か", ""))).is_err());
        assert!(edit(&mut rules, -1, "", Some(Rule::new("ka", "か\t", ""))).is_err());
        assert_eq!(romaji::format_rules(&rules), "ka\tか\n");
    }

    #[test]
    fn import_accepts_utf16_but_requires_usable_rows_within_the_limit() {
        let bytes: Vec<_> = "\u{feff}tt\tっ\tt\r\n\tinvalid\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(
            parse_import(&bytes).unwrap(),
            (vec![Rule::new("tt", "っ", "t")], 1)
        );
        assert!(parse_import(b"no table").is_err());
        assert!(parse_import(b"ka\t\0a").is_err());
        let mut large = b"a\ta\n".to_vec();
        large.resize(romaji::MAX_TABLE_BYTES as usize + 1, b'\n');
        assert!(parse_import(&large).is_err());
    }
}
