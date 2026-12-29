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
        lines += [p+1,box.origin.x,612-box.origin.y-box.size.height,box.size.height,match[0]].join("\t")+"\n";
    }
    $.NSFileHandle.fileHandleWithStandardOutput.writeData($(lines).dataUsingEncoding($.NSUTF8StringEncoding));
}
"#;

struct Line {
    height: i32,
    words: Vec<(i32, String)>,
}

pub(in crate::recorded) fn body_words(
    pdf: &[u8],
    mut read: impl FnMut(usize, i32, i32, i32, &str),
) {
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
    for line in raw.lines() {
        let cols: Vec<_> = line.split('\t').collect();
        let (p, x, y, height, word) = if mac {
            (cols[0], cols[1], cols[2], cols[3], cols[4])
        } else if cols[0] == "5" {
            (cols[1], cols[6], cols[7], cols[9], cols[11])
        } else {
            continue;
        };
        let x = x.parse::<f64>().unwrap().round() as i32;
        let y = y.parse::<f64>().unwrap().round() as i32;
        if (103..556).contains(&y) {
            let height = (height.parse::<f64>().unwrap() * 100.).round() as i32;
            read(p.parse().unwrap(), x, y, height, word);
        }
    }
}

fn lines(pdf: &[u8]) -> BTreeMap<(usize, i32), Line> {
    let mut lines = BTreeMap::new();
    body_words(pdf, |page, x, y, height, word| {
        let line = lines.entry((page, y)).or_insert_with(|| Line {
            height,
            words: vec![],
        });
        assert_eq!(line.height, height);
        line.words.push((x, word.to_owned()));
    });
    lines
}

pub(in crate::recorded) fn decoded(s: &str) -> String {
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
    // Why: A wrapped ID may start with any row marker. Measure the first heading in the finished PDF.
    let lines = lines(pdf);
    let heading_height = lines
        .first_key_value()
        .expect("Missing input listing")
        .1
        .height;
    let mut in_heading = false;
    let mut continued = false;
    let mut page = 0;
    for ((next, _), line) in lines {
        let header = line.height == heading_height;
        let mut tokens = line.words;
        tokens.sort();
        let (x, first) = &tokens[0];
        if page != next {
            assert!(header && !in_heading);
            page = next;
        }
        if header {
            assert!(!continued && *x < 90);
            if !in_heading {
                assert_eq!(first, "Record");
                group.clear();
            }
            in_heading = true;
        } else {
            assert!(!in_heading || *x < 90);
            in_heading = false;
            if continued {
                assert!(*x < 90 && first == "(cont.)");
                continued = false;
                tokens.remove(0);
            } else if *x < 90 {
                let index = first.parse::<usize>().expect("Missing input row number");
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
                    continued = true;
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
    assert!(!in_heading && !continued);
    for row in &mut rows {
        for col in &mut row.columns {
            *col = decoded(col);
        }
    }
    rows
}
