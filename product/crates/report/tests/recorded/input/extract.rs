use crate::support::extract;
use std::collections::BTreeMap;

// Why: PDFKit's character bounds can use a different index from the extracted string. Select each word by its range.
const PDFKIT: &str = r#"
ObjC.import('PDFKit');
const input = $.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile;
const pdf = $.PDFDocument.alloc.initWithData(input);
if (!pdf.pageCount || pdf.isLocked) throw new Error("Unreadable input listing");
for (let p=0; p<pdf.pageCount; p++) {
    const page=pdf.pageAtIndex(p), text=ObjC.unwrap(page.string);
    let lines="", match;
    const tokens=/\S+/g;
    while ((match=tokens.exec(text))) {
        const box=page.selectionForRange($.NSMakeRange(match.index,match[0].length)).boundsForPage(page);
        lines += [p+1,box.origin.x,612-box.origin.y-box.size.height,match[0]].join("\t")+"\n";
    }
    $.NSFileHandle.fileHandleWithStandardOutput.writeData($(lines).dataUsingEncoding($.NSUTF8StringEncoding));
}
"#;

fn lines(pdf: &[u8]) -> BTreeMap<(usize, i32), Vec<(i32, String)>> {
    let mac = cfg!(target_os = "macos");
    let raw = if mac {
        extract(
            "/usr/bin/osascript",
            &["-l", "JavaScript", "-e", PDFKIT],
            pdf,
        )
    } else {
        extract("pdftotext", &["-tsv", "-enc", "UTF-8", "-", "-"], pdf)
    };
    let mut lines = BTreeMap::new();
    for line in raw.lines() {
        let cols: Vec<_> = line.split('\t').collect();
        let (p, x, y, word) = if mac {
            (cols[0], cols[1], cols[2], cols[3])
        } else if cols[0] == "5" {
            (cols[1], cols[6], cols[7], cols[11])
        } else {
            continue;
        };
        let x = x.parse::<f64>().unwrap().round() as i32;
        let y = y.parse::<f64>().unwrap().round() as i32;
        if (103..556).contains(&y) {
            lines
                .entry((p.parse().unwrap(), y))
                .or_insert_with(Vec::new)
                .push((x, word.to_owned()));
        }
    }
    lines
}

fn decoded(s: &str) -> String {
    let mut result = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '~' {
            result.push(c);
            continue;
        }
        match chars.next().unwrap() {
            '~' => result.push('~'),
            '+' => assert_eq!(chars.next(), Some(' ')),
            '{' => {
                let hex: String = chars.by_ref().take_while(|c| *c != '}').collect();
                result.push(char::from_u32(u32::from_str_radix(&hex, 16).unwrap()).unwrap());
            }
            _ => panic!("Unknown text key in {s}"),
        }
    }
    result
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct InputRow {
    pub group: String,
    pub columns: [String; 3],
}

pub(super) fn rows(pdf: &[u8]) -> Vec<InputRow> {
    let mut rows: Vec<InputRow> = vec![];
    let mut group = String::new();
    let mut header = false;
    let mut page = 0;
    for ((next, _), mut tokens) in lines(pdf) {
        tokens.sort();
        let (x, first) = &tokens[0];
        if page != next {
            assert_eq!(first, "Record");
            page = next;
        }
        if *x < 90 {
            if first == "Record" {
                group.clear();
                header = true;
            } else if first == "(cont.)" {
                tokens.remove(0);
            } else if let Ok(index) = first.parse::<usize>() {
                header = false;
                tokens.remove(0);
                if index == rows.len() {
                    assert_eq!(rows.last().unwrap().group, decoded(&group));
                    assert_eq!(tokens[0].1, "Continued");
                    assert_eq!(tokens[1].1, "|");
                    let key = tokens[2..]
                        .iter()
                        .map(|(_, v)| v.as_str())
                        .collect::<Vec<_>>()
                        .join(" ");
                    assert_eq!(decoded(&key), decoded(&rows.last().unwrap().columns[0]));
                    continue;
                }
                assert_eq!(index, rows.len() + 1);
                rows.push(InputRow {
                    group: decoded(&group),
                    ..Default::default()
                });
            }
        }
        for (x, token) in tokens {
            let dst = if header {
                &mut group
            } else {
                let column = match x {
                    91..=281 => 0,
                    282..=487 => 1,
                    488..=759 => 2,
                    _ => panic!("Unexpected column position {x}"),
                };
                &mut rows.last_mut().unwrap().columns[column]
            };
            if !dst.is_empty() {
                dst.push(' ')
            }
            dst.push_str(&token);
        }
    }
    for row in &mut rows {
        for col in &mut row.columns {
            *col = decoded(col);
        }
    }
    rows
}
