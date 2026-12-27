//! Drops from images, models and sounds the texts other programs leave in them: some store the path of
//! the original file, with the person's name in it. What cannot be read is left as it is.

use serde_json::Value;

/// `bytes` of a file called `name`, without those texts.
pub fn clean(name: &str, bytes: Vec<u8>) -> Vec<u8> {
    let cleaned = match name
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => png(&bytes),
        Some("glb") => glb(&bytes),
        // Sounds are played by what they are, not by their name.
        Some("wav" | "ogg") => wav(&bytes),
        _ => None,
    };
    cleaned.unwrap_or(bytes)
}

/// A PNG without its text, EXIF and date chunks.
fn png(bytes: &[u8]) -> Option<Vec<u8>> {
    let (signature, mut rest) = bytes.split_at_checked(8)?;
    if signature != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut out = signature.to_vec();
    while !rest.is_empty() {
        let size = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        let (chunk, next) = rest.split_at_checked(size.checked_add(12)?)?;
        if !matches!(
            &chunk[4..8],
            b"tEXt" | b"zTXt" | b"iTXt" | b"eXIf" | b"tIME"
        ) {
            out.extend_from_slice(chunk);
        }
        // Anything after the end is not the picture.
        if &chunk[4..8] == b"IEND" {
            break;
        }
        rest = next;
    }
    Some(out)
}

/// A WAV with only its format and its samples.
fn wav(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut out = bytes[..12].to_vec();
    let mut rest = &bytes[12..];
    loop {
        let size = u32::from_le_bytes(rest.get(4..8)?.try_into().ok()?) as usize;
        if &rest[..4] == b"data" && rest.len() - 8 < size {
            // A recording that was cut off: its whole frames are played.
            let frame = u16::from_le_bytes(out.get(32..34)?.try_into().ok()?) as usize;
            let kept = rest.len() - 8;
            let kept = kept - kept.checked_rem(frame)?;
            out.extend_from_slice(b"data");
            out.extend_from_slice(&(kept as u32).to_le_bytes());
            out.extend_from_slice(&rest[8..8 + kept]);
            out.resize(out.len().next_multiple_of(2), 0);
            break;
        }
        let (chunk, next) = rest.split_at_checked(size.checked_add(8)?)?;
        let kind = &chunk[..4];
        if matches!(kind, b"fmt " | b"data") {
            out.extend_from_slice(chunk);
            // Chunks have an even length.
            out.resize(out.len().next_multiple_of(2), 0);
        }
        if kind == b"data" {
            break;
        }
        rest = next.get(size % 2..)?;
    }
    let size = u32::try_from(out.len() - 8).ok()?;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    Some(out)
}

/// A JPEG without EXIF, XMP, Photoshop data or comments. Its color profile stays.
fn jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    let (start, mut rest) = bytes.split_at_checked(2)?;
    if start != [0xff, 0xd8] {
        return None;
    }
    let mut out = start.to_vec();
    loop {
        let head = rest.get(..4)?;
        if head[0] != 0xff {
            return None;
        }
        // After "start of scan" there is only picture.
        if head[1] == 0xda {
            out.extend_from_slice(rest);
            return Some(out);
        }
        let size = u16::from_be_bytes([head[2], head[3]]) as usize;
        let (segment, next) = rest.split_at_checked(size + 2)?;
        if !matches!(head[1], 0xe1 | 0xed | 0xfe) {
            out.extend_from_slice(segment);
        }
        rest = next;
    }
}

/// A binary glTF without `extras` or image names, and with its images cleaned.
fn glb(bytes: &[u8]) -> Option<Vec<u8>> {
    let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if bytes.get(..4)? != b"glTF" || bytes.get(16..20)? != b"JSON" {
        return None;
    }
    let json_end = 20usize.checked_add(word(12)? as usize)?;
    let mut json: Value = serde_json::from_slice(bytes.get(20..json_end)?).ok()?;
    let mut binary = bytes.get(json_end..)?.to_vec();

    drop_extras(&mut json);
    let mut views = Vec::new();
    for image in json
        .get_mut("images")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        image.as_object_mut()?.remove("name");
        views.extend(image.get("bufferView").and_then(Value::as_u64));
    }
    for view in views {
        let view = json.get_mut("bufferViews")?.get_mut(view as usize)?;
        let at = view.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let size = view.get("byteLength")?.as_u64()? as usize;
        // The binary chunk has 8 bytes of header.
        let picture = binary.get_mut(8 + at..(8 + at).checked_add(size)?)?;
        if let Some(cleaned) = png(picture).or_else(|| jpeg(picture)) {
            let (used, rest) = picture.split_at_mut(cleaned.len());
            used.copy_from_slice(&cleaned);
            rest.fill(0);
            view["byteLength"] = cleaned.len().into();
        }
    }

    let mut text = serde_json::to_vec(&json).ok()?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&bytes[..8]);
    out.extend_from_slice(&((20 + text.len() + binary.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&binary);
    Some(out)
}

fn drop_extras(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("extras");
            map.values_mut().for_each(drop_extras);
        }
        Value::Array(list) => list.iter_mut().for_each(drop_extras),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"/home/ana/secreto.blend";

    fn has_secret(bytes: &[u8]) -> bool {
        bytes.windows(SECRET.len()).any(|w| w == SECRET)
    }

    fn png_with_secret() -> Vec<u8> {
        let mut plain = Vec::new();
        image::RgbaImage::from_pixel(3, 2, image::Rgba([9, 8, 7, 255]))
            .write_to(
                &mut std::io::Cursor::new(&mut plain),
                image::ImageFormat::Png,
            )
            .unwrap();
        let mut chunk = (SECRET.len() as u32).to_be_bytes().to_vec();
        chunk.extend_from_slice(b"tEXt");
        chunk.extend_from_slice(SECRET);
        chunk.extend_from_slice(&[0; 4]);
        plain.splice(33..33, chunk); // after IHDR
        plain
    }

    #[test]
    fn png_keeps_the_picture_and_loses_the_texts() {
        let mut dirty = png_with_secret();
        dirty.extend_from_slice(b"\0after the end");
        assert!(has_secret(&dirty));
        let cleaned = clean("a.PNG", dirty);
        assert!(!has_secret(&cleaned));
        let picture = image::load_from_memory(&cleaned).unwrap().into_rgba8();
        assert_eq!(picture.dimensions(), (3, 2));
        assert_eq!(picture.get_pixel(0, 0).0, [9, 8, 7, 255]);
    }

    fn riff(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut body = b"WAVE".to_vec();
        for (kind, data) in chunks {
            body.extend(*kind);
            body.extend((data.len() as u32).to_le_bytes());
            body.extend(*data);
            body.resize(body.len().next_multiple_of(2), 0);
        }
        let mut file = b"RIFF".to_vec();
        file.extend((body.len() as u32).to_le_bytes());
        file.extend(body);
        file
    }

    #[test]
    fn wav_without_other_chunks() {
        let fmt: &[u8] = b"\x01\0\x01\0\x22\x56\0\0\x22\x56\0\0\x01\0\x08\0";
        let samples: &[u8] = &[1, 2, 3, 4, 5];
        let dirty = riff(&[
            (b"bext", SECRET),
            (b"fmt ", fmt),
            (b"LIST", SECRET),
            (b"data", samples),
            (b"iXML", SECRET),
        ]);
        assert!(has_secret(&dirty));
        let only = riff(&[(b"fmt ", fmt), (b"data", samples)]);
        assert_eq!(clean("a.WAV", dirty.clone()), only);
        // The engine plays it whatever its name says.
        assert_eq!(clean("a.ogg", dirty), only);
    }

    #[test]
    fn a_wav_that_was_cut_off_keeps_its_whole_samples() {
        // 16 bits, one channel: frames of 2 bytes.
        let fmt: &[u8] = b"\x01\0\x01\0\x22\x56\0\0\x44\xac\0\0\x02\0\x10\0";
        let chunks = |samples| riff(&[(b"bext", SECRET), (b"fmt ", fmt), (b"data", samples)]);
        let mut cut = chunks(&[1, 2, 3, 4, 5, 6, 7, 8]);
        cut.truncate(cut.len() - 3);
        let only = riff(&[(b"fmt ", fmt), (b"data", &[1, 2, 3, 4])]);
        assert_eq!(clean("a.wav", cut), only);
    }

    #[test]
    fn jpeg_loses_exif_and_comments() {
        let mut dirty = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2];
        for marker in [0xe1, 0xfe] {
            dirty.extend([0xff, marker, 0, 2 + SECRET.len() as u8]);
            dirty.extend_from_slice(SECRET);
        }
        dirty.extend([0xff, 0xda, 0, 2, 5, 5, 0xff, 0xd9]);
        let cleaned = jpeg(&dirty).unwrap();
        assert_eq!(
            cleaned,
            [0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xda, 0, 2, 5, 5, 0xff, 0xd9]
        );
    }

    #[test]
    fn glb_loses_extras_names_and_the_texts_of_its_images() {
        let mut picture = png_with_secret();
        // Some programs count the padding as part of the picture.
        picture.resize(picture.len().next_multiple_of(4) + 4, 0);
        let secret = String::from_utf8_lossy(SECRET);
        let mut json = format!(
            r#"{{"asset":{{"version":"2.0","copyright":"Ana"}},"extras":{{"f":"{secret}"}},
            "images":[{{"name":"{secret}","bufferView":0}}],
            "bufferViews":[{{"buffer":0,"byteLength":{}}}],
            "nodes":[{{"name":"casa","extras":"{secret}"}}],
            "buffers":[{{"byteLength":{}}}]}}"#,
            picture.len(),
            picture.len()
        )
        .into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut dirty = b"glTF\x02\0\0\0".to_vec();
        dirty.extend(((28 + json.len() + picture.len()) as u32).to_le_bytes());
        dirty.extend((json.len() as u32).to_le_bytes());
        dirty.extend(b"JSON");
        dirty.extend(&json);
        dirty.extend((picture.len() as u32).to_le_bytes());
        dirty.extend(b"BIN\0");
        dirty.extend(&picture);

        let cleaned = clean("casa.glb", dirty);
        assert!(!has_secret(&cleaned));
        let size = u32::from_le_bytes(cleaned[8..12].try_into().unwrap());
        assert_eq!(size as usize, cleaned.len());
        let text = String::from_utf8_lossy(&cleaned);
        assert!(text.contains("Ana"), "the author's credit stays");
        assert!(
            text.contains("casa"),
            "node names stay: animations use them"
        );
    }

    #[test]
    fn what_cannot_be_read_is_left_alone() {
        for name in ["a.png", "a.glb", "a.ogg", "a.wav"] {
            assert_eq!(clean(name, b"broken".to_vec()), b"broken");
        }
        let cut = riff(&[(b"LIST", SECRET), (b"fmt ", &[1; 16])]);
        assert_eq!(clean("a.wav", cut.clone()), cut, "without samples");
        assert_eq!(png(b"\x89PNG\r\n\x1a\n\xff\xff\xff\xff"), None);
    }
}
