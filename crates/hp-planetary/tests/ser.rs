use hp_planetary::video::{Error, SerReader, TimeTable, VideoReader};
use std::io::Cursor;

fn ser(color: u32, bits: u32, count: u32, pixels: &[u8], times: &[u64]) -> Vec<u8> {
    let mut bytes = b"LUCAM-RECORDER".to_vec();
    for field in [0, color, 0, 2, 2, bits, count] {
        bytes.extend(field.to_le_bytes());
    }
    bytes.resize(178, 0);
    bytes[82..91].copy_from_slice(b"CAM\0noise");
    bytes[170..178].copy_from_slice(&638713702242747106u64.to_le_bytes());
    bytes.extend(pixels);
    for t in times {
        bytes.extend(t.to_le_bytes());
    }
    bytes
}

#[test]
fn positions_and_times_remain_independent() {
    let start = 638713702242561773;
    let data = ser(0, 8, 2, &[1, 2, 3, 4, 5, 6, 7, 8], &[start, start + 1]);
    let mut reader = SerReader::open(Cursor::new(data)).unwrap();
    let d = reader.description();
    assert_eq!(d.camera, "CAM");
    assert_eq!(d.time_table, TimeTable::Ordered);
    assert_eq!(d.frame_utc_bounds, Some([start.to_string(), (start + 1).to_string()]));
    assert_eq!(d.header_utc_ticks.as_deref(), Some("638713702242747106"));
    assert_eq!(reader.frame(1).unwrap().utc_ticks, Some(start + 1));
    assert!(matches!(reader.frame(2), Err(Error::OutOfRange)));
    let first = reader.frame(0).unwrap();
    assert_eq!(first.utc_ticks, Some(start));
    assert_eq!(first.bytes(), [1, 2, 3, 4]);
    assert_eq!(first.preview(1, false).rgb, [4, 4, 4]);
}

#[test]
fn only_complete_frames_and_trustworthy_times() {
    for (n, times, status, readable) in [
        (7, vec![], TimeTable::Absent, 1),
        (8, vec![], TimeTable::Absent, 2),
        (8, vec![100], TimeTable::Partial, 2),
        (8, vec![1, 1], TimeTable::Invalid, 2),
        (8, vec![100, 30], TimeTable::Invalid, 2),
        (8, vec![0, 12], TimeTable::Invalid, 2),
        (8, vec![1, u64::MAX], TimeTable::Invalid, 2),
    ] {
        let mut reader = SerReader::open(Cursor::new(ser(0, 8, 2, &vec![0; n], &times))).unwrap();
        assert_eq!(reader.description().time_table, status);
        assert_eq!(reader.description().frame_utc_bounds, None);
        assert_eq!(reader.description().readable, readable);
        assert_eq!(reader.frame(0).unwrap().utc_ticks, None);
        assert!(reader.frame(readable).is_err());
    }
}

#[test]
fn time_bounds_cross_validation_blocks() {
    let mut times: Vec<u64> = (1..=1025).collect();
    let open = |times: &[u64]| SerReader::open(Cursor::new(ser(0, 8, 1025, &[0; 4100], times))).unwrap();
    let mut reader = open(&times);
    assert_eq!(reader.description().frame_utc_bounds, Some(["1".into(), "1025".into()]));
    assert_eq!(reader.frame(1024).unwrap().utc_ticks, Some(1025));
    times[1024] = times[1023];
    let mut reader = open(&times);
    assert_eq!(reader.description().time_table, TimeTable::Invalid);
    assert_eq!(reader.description().frame_utc_bounds, None);
    assert_eq!(reader.frame(0).unwrap().utc_ticks, None);
}

#[test]
fn rejected_headers() {
    let read = |b| SerReader::open(Cursor::new(b));
    let mut bytes = ser(0, 8, 1, &[1; 4], &[]);
    assert!(matches!(read(bytes[..177].to_vec()), Err(Error::InvalidHeader)));
    bytes[0] = 0;
    assert!(matches!(read(bytes), Err(Error::InvalidHeader)));
    for (color, bits) in [(0, 12), (8, 12), (100, 8), (10, 8)] {
        assert!(matches!(
            read(ser(color, bits, 1, &[], &[])),
            Err(Error::UnsupportedFormat)
        ));
    }
    let mut huge = ser(101, 8, u32::MAX, &[], &[]);
    huge[26..34].fill(255);
    assert!(matches!(read(huge), Err(Error::SizeOverflow)));
    assert!(matches!(read(ser(0, 8, 1, &[0; 3], &[])), Err(Error::NoUsableFrames)));
    assert!(matches!(read(ser(0, 8, 1, &[0; 13], &[])), Err(Error::InvalidHeader)));
}

#[test]
fn color16_keeps_frame_boundaries_channel_order_and_endianness() {
    for (color, values) in [
        (8, vec![0xf103u16, 0x8105, 0x8105, 0x2307]),
        (100, [0xf103u16, 0x8105, 0x2307].repeat(4)),
        (101, [0x2307u16, 0x8105, 0xf103].repeat(4)),
    ] {
        let pixels: Vec<_> = values.into_iter().flat_map(u16::to_le_bytes).collect();
        let mut data = ser(
            color,
            16,
            2,
            &[vec![0; pixels.len()], pixels.clone()].concat(),
            &[100, 200],
        );
        for flag in [0, 1] {
            data[22] = flag;
            let mut r = SerReader::open(Cursor::new(&data)).unwrap();
            let f = r.frame(1).unwrap();
            assert_eq!(f.utc_ticks, Some(200));
            assert_eq!(f.preview(2, flag == 1).rgb, [0xf1, 0x81, 0x23].repeat(4));
            assert_eq!(f.preview(2, flag == 0).rgb, [3, 5, 7].repeat(4));
            assert!(f.mono16(false).is_none());
            assert_eq!(f.bytes(), pixels);
            assert_eq!(r.frame(0).unwrap().bytes(), vec![0; pixels.len()]);
        }
        data[22] = 2;
        assert!(matches!(
            SerReader::open(Cursor::new(data)),
            Err(Error::UnsupportedFormat)
        ));
        let partial = ser(color, 16, 1, &pixels[1..], &[]);
        assert!(matches!(
            SerReader::open(Cursor::new(partial)),
            Err(Error::NoUsableFrames)
        ));
    }
}

#[test]
fn previews_do_not_change_bayer_or_bgr() {
    for (color, bytes) in [
        (8, vec![200, 80, 80, 30]),
        (9, vec![80, 200, 30, 80]),
        (101, [30, 80, 200].repeat(4)),
    ] {
        let f = SerReader::open(Cursor::new(ser(color, 8, 1, &bytes, &[])))
            .unwrap()
            .frame(0)
            .unwrap();
        assert_eq!(f.preview(256, false).rgb, [200, 80, 30].repeat(4));
        assert_eq!(f.bytes(), bytes);
    }
}

#[test]
fn mono16_keeps_low_bits_and_override_is_reversible() {
    for flag in [0, 1] {
        let mut data = ser(0, 16, 1, &[1, 2, 3, 4, 5, 6, 7, 8], &[]);
        data[22] = flag;
        let f = SerReader::open(Cursor::new(data)).unwrap().frame(0).unwrap();
        for swap in [true, false] {
            let big = (flag == 1) ^ swap;
            assert_eq!(f.mono16(swap).unwrap().next(), Some(if big { 0x0102 } else { 0x0201 }));
            assert_eq!(f.preview(2, swap).rgb[0], if big { 1 } else { 2 });
        }
    }
}
