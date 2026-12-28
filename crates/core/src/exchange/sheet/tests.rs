use std::time::{Duration, Instant};

use super::*;

fn read(content: impl AsRef<[u8]>) -> Sheet {
    Sheet::read(content.as_ref(), Layout::default()).unwrap()
}

fn cells(sheet: &Sheet) -> Vec<Vec<&str>> {
    let rows = sheet.rows.iter();
    rows.map(|row| row.cells.iter().map(String::as_str).collect())
        .collect()
}

#[test]
fn finds_the_separator_and_the_header() {
    // The decimal commas would make columns too, but not as many in each row.
    let french = "Date;Libellé;Montant\n31/03/2024;Fonds;12,5\n01/04/2024;Autre;3\n";
    let sheet = read(french);
    assert_eq!((sheet.separator, sheet.width), (';', 3));
    assert_eq!(
        sheet.header.as_deref().unwrap(),
        ["Date", "Libellé", "Montant"]
    );
    assert_eq!(
        cells(&sheet),
        [
            ["31/03/2024", "Fonds", "12,5"],
            ["01/04/2024", "Autre", "3"]
        ]
    );
    assert_eq!(sheet.rows[1].number, 3);

    for separator in SEPARATORS {
        let text =
            "Date;Name;Quantity\r\n2024-03-31;Fund;12\r\n".replace(';', &separator.to_string());
        let sheet = read(&text);
        assert_eq!((sheet.separator, sheet.width), (separator, 3));
        assert_eq!(sheet.header.unwrap().len(), 3);
    }
}

#[test]
fn leaves_out_what_comes_before_the_header_and_empty_rows() {
    let text = "Account 123\n\nExported on;2024-04-01\nDate;Name;Quantity\n;;\n2024-03-31;Fund;12\n\n2024-04-01;Fund;1;\nTotal;;13";
    let sheet = read(text);
    assert_eq!((sheet.preamble, sheet.rows.len()), (2, 3));
    assert_eq!(sheet.rows[0].number, 6);
    assert_eq!(sheet.rows[1].cells.len(), 4);

    let bare = "2024-03-31,Fund,12\n2024-04-01,Fund,3\n";
    let sheet = read(bare);
    assert_eq!((sheet.header, sheet.rows.len()), (None, 2));
    let with_header = |has_header| Layout {
        has_header: Some(has_header),
        ..Layout::default()
    };
    let sheet = Sheet::read(bare.as_bytes(), with_header(true)).unwrap();
    assert_eq!(
        (sheet.header.unwrap()[1].as_str(), sheet.rows.len()),
        ("Fund", 1)
    );
    let sheet = Sheet::read(text.as_bytes(), with_header(false)).unwrap();
    assert_eq!((sheet.header, sheet.rows.len()), (None, 6));
}

#[test]
fn reads_quotes_with_everything_inside() {
    let sheet = read("a,b\n\"x, \"\"y\"\"\nz\",1\nsize 5\",\"q\"r\n\"\",e\n");
    assert_eq!(
        cells(&sheet),
        [["x, \"y\"\nz", "1"], ["size 5\"", "qr"], ["", "e"]]
    );
    let numbers: Vec<_> = sheet.rows.iter().map(|row| row.number).collect();
    assert_eq!(numbers, [2, 4, 5]);
    // The row where it starts, not the end of the file.
    let error = Sheet::read(b"a,b\n1,\"2\n3,4\n", Layout::default()).unwrap_err();
    assert!(matches!(error, Error::MalformedTable(2)));
    let decimals = b"a;b;c\n\"1,5;2,5;3\n1,5;2,5;3\n";
    let error = Sheet::read(decimals, Layout::default()).unwrap_err();
    assert!(matches!(error, Error::MalformedTable(2)));
}

#[test]
fn reads_the_usual_encodings() {
    let text = "Libellé;Prix €\nCafé’s;5\n";
    let utf_16 = |mark: u16, write: fn(u16) -> [u8; 2]| -> Vec<u8> {
        let units = [mark].into_iter().chain(text.encode_utf16());
        units.flat_map(write).collect()
    };
    let windows = b"Libell\xe9;Prix \x80\nCaf\xe9\x92s;5\n".to_vec();
    for (content, encoding) in [
        (text.as_bytes().to_vec(), Encoding::Utf8),
        ([b"\xef\xbb\xbf", text.as_bytes()].concat(), Encoding::Utf8),
        (utf_16(0xfeff, u16::to_le_bytes), Encoding::Utf16),
        (utf_16(0xfeff, u16::to_be_bytes), Encoding::Utf16),
        (windows, Encoding::Windows1252),
    ] {
        let sheet = read(content);
        assert_eq!(sheet.encoding, encoding);
        assert_eq!(sheet.header.as_deref().unwrap(), ["Libellé", "Prix €"]);
        assert_eq!(cells(&sheet), [["Café’s", "5"]]);
    }
}

#[test]
fn follows_the_separator_a_spreadsheet_or_the_user_names() {
    let sheet = read("sep=|\r\na;b|c\r\n1;2|3\r\n");
    assert_eq!((sheet.separator, sheet.rows[0].number), ('|', 3));
    let layout = Layout {
        separator: Some(','),
        ..Layout::default()
    };
    let sheet = Sheet::read("a;b,c\n1;2,3\n".as_bytes(), layout).unwrap();
    assert_eq!(cells(&sheet), [["1;2", "3"]]);
    // One that is not there gives one column, for the user to see it.
    let sheet = Sheet::read(b"a;b\n1;2\n", layout).unwrap();
    assert_eq!(sheet.width, 1);
}

#[test]
fn refuses_what_is_no_table_or_too_large() {
    let read = |content: &[u8]| Sheet::read(content, Layout::default()).unwrap_err();
    for content in [
        &b""[..],
        b"one column\nonly\n",
        b"SQLite format 3\0;;;\n;;;",
        b"\xef\xbb\xbfa;\xff\n",
        b"\xff\xfea",
        b"\xff\xfe\x00\xd8",
    ] {
        assert!(matches!(read(content), Error::NotATable));
    }
    let long = format!("a;b\n1;{}\n", "x".repeat(MAX_CELL + 1));
    assert!(matches!(read(long.as_bytes()), Error::MalformedTable(2)));
    let wide = format!("a;b\n{}\n", ";".repeat(MAX_COLUMNS));
    assert!(matches!(read(wide.as_bytes()), Error::MalformedTable(2)));
    let many = "a;1\n".repeat(MAX_ROWS + 1);
    assert!(matches!(read(many.as_bytes()), Error::TooLarge));
    assert_eq!(super::tests::read(&many[4..]).rows.len(), MAX_ROWS);
    let row = format!("{}\n", ";1".repeat(MAX_COLUMNS - 1));
    let many = row.repeat(MAX_CELLS / MAX_COLUMNS + 1);
    assert!(matches!(read(many.as_bytes()), Error::TooLarge));

    assert!(matches!(
        receive(std::io::repeat(b';')),
        Err(Error::TooLarge)
    ));
}

/// Files made of the characters that matter to the parser: none may stop or slow it down.
#[test]
fn reads_or_refuses_any_file_quickly() {
    const PIECES: [&[u8]; 14] = [
        b"\"",
        b"\"\"",
        b";",
        b",",
        b"\t",
        b"\n",
        b"\r\n",
        b"\r",
        b"a",
        b"1,5",
        b"\xe9",
        b"\xc3\xa9",
        b"\0",
        b"sep=;\n",
    ];
    let mut random = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = |limit: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        usize::try_from(random % limit as u64).unwrap()
    };
    let start = Instant::now();
    let mut readable = 0;
    for _ in 0..20_000 {
        // Rarely one of the last ones, which make the whole file unreadable.
        let kinds = if next(10) == 0 { PIECES.len() } else { 10 };
        let length = next(60);
        let content: Vec<_> = (0..length)
            .flat_map(|_| PIECES[next(kinds)])
            .copied()
            .collect();
        let Ok(sheet) = Sheet::read(&content, Layout::default()) else {
            continue;
        };
        readable += 1;
        assert!(
            sheet
                .rows
                .windows(2)
                .all(|rows| rows[0].number < rows[1].number)
        );
        assert!(sheet.rows.iter().all(|row| !row.is_empty()));
    }
    assert!(readable > 5_000, "{readable}");

    // Large ones, made to be slow: every other separator sees one endless cell or row.
    for piece in [
        "\"",
        "\"\n\"",
        ";",
        "\"a\"\"",
        "\n",
        "a;b\n",
        "\"a\nb\";c\n",
    ] {
        let content = piece.repeat(4 << 20 >> piece.len().ilog2());
        let _ = Sheet::read(content.as_bytes(), Layout::default());
    }
    assert!(start.elapsed() < Duration::from_secs(60));
}
