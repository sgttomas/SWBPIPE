use std::io::Write;
use std::process::{Command, Stdio};

// Why: Match Poppler's page boundaries, including blank pages, without an extra newline from osascript.
const PDFKIT: &str = r#"
ObjC.import("PDFKit");
const data = $.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile;
const doc = $.PDFDocument.alloc.initWithData(data);
if (!doc.pageCount || doc.isLocked) throw new Error("No readable PDF pages");
const output = $.NSFileHandle.fileHandleWithStandardOutput;
for (let i = 0; i < doc.pageCount; i++) {
    const text = ObjC.unwrap(doc.pageAtIndex(i).string) || "";
    output.writeData($(text + "\f").dataUsingEncoding($.NSUTF8StringEncoding));
}
"#;

/// Extract each page independently of the report writer, in document order.
pub fn pages(pdf: &[u8]) -> Vec<String> {
    let (program, args): (_, &[&str]) = if cfg!(target_os = "macos") {
        ("/usr/bin/osascript", &["-l", "JavaScript", "-e", PDFKIT])
    } else {
        ("pdftotext", &["-layout", "-enc", "UTF-8", "-", "-"])
    };
    extract(program, args, pdf)
        .strip_suffix('\x0c')
        .expect("missing final PDF page terminator")
        .split('\x0c')
        .map(str::to_owned)
        .collect()
}

pub fn extract(program: &str, args: &[&str], pdf: &[u8]) -> String {
    let mut reader = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|err| panic!("start {program}: {err}"));
    let mut stdin = reader.stdin.take().unwrap();
    let (input, output) = std::thread::scope(|scope| {
        let write = scope.spawn(move || stdin.write_all(pdf));
        let output = reader.wait_with_output().expect("wait for PDF reader");
        (write.join().unwrap(), output)
    });
    assert!(
        output.status.success(),
        "PDF reader failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    input.expect("send PDF bytes to reader");
    String::from_utf8(output.stdout).expect("UTF-8 PDF text")
}
