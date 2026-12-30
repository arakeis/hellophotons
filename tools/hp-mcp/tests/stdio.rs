//! Dialogue avec le vrai binaire. Tout texte parasite sur stdout casse ce client.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use tempfile::tempdir;

struct Client {
    child: Child,
    replies: BufReader<ChildStdout>,
    id: u32,
}

impl Client {
    fn new(root: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_hp-mcp"))
            .arg("--root")
            .arg(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let replies = BufReader::new(child.stdout.take().unwrap());
        let mut client = Self { child, replies, id: 0 };
        let info = client.request(
            "initialize",
            json!({
                "protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}
            }),
        );
        assert_eq!(info["serverInfo"]["name"], "hp-mcp");
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        client
    }

    fn send(&mut self, message: Value) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{message}").unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params}));
        let mut line = String::new();
        self.replies.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], self.id);
        assert!(response.get("error").is_none(), "{response}");
        response["result"].clone()
    }

    fn call(&mut self, tool: &str, args: Value, expect_error: bool) -> Value {
        let result = self.request("tools/call", json!({"name":tool,"arguments":args}));
        assert_eq!(result["isError"].as_bool().unwrap_or(false), expect_error, "{result}");
        let text: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(result["structuredContent"], text);
        text
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.child.stdin.take();
        self.child.wait().unwrap();
    }
}

#[test]
fn needs_a_dedicated_folder() {
    for args in [vec![], vec!["--root", "."], vec!["--root", "/"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_hp-mcp")).args(args).output().unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn only_known_files_under_root_and_no_links() {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("Ciel");
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("Brutes")).unwrap();
    for file in ["M51.XISF", "secret.json", ".masqué.fits", "B.tif"] {
        fs::write(root.join(file), b"").unwrap();
    }
    fs::write(tmp.path().join("hors.fits"), b"").unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(tmp.path(), root.join("ailleurs")).unwrap();
        std::os::unix::fs::symlink(root.join("B.tif"), root.join("lien.fits")).unwrap();
    }
    let mut client = Client::new(&root);
    let list = client.request("tools/list", json!({}));
    let tools = list["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 8);
    let dust = tools.iter().find(|t| t["name"] == "detect_dust").unwrap();
    assert!(dust["description"].as_str().unwrap().contains("ByeByeDonut"));
    for tool in tools {
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
        assert_eq!(tool["annotations"]["destructiveHint"], false);
        assert_eq!(tool["annotations"]["openWorldHint"], false);
    }
    let page = client.call("list_files", json!({"limit":2}), false);
    assert_eq!(
        page,
        json!({"entries":[{"kind":"tiff","path":"B.tif"},{"kind":"folder","path":"Brutes"}],"total":3,"nextOffset":2})
    );
    let end = client.call("list_files", json!({"offset":2}), false);
    assert_eq!(end["entries"][0]["path"], "M51.XISF");
    assert!(end["nextOffset"].is_null());
    for folder in ["..", "ailleurs", "/", "Brutes/..", "Brutes\\..", ".secret"] {
        client.call("list_files", json!({"folder":folder}), true);
    }
    for path in [
        "../hors.fits",
        "ailleurs/hors.fits",
        "lien.fits",
        "/hors.fits",
        ".masqué.fits",
        "secret.json",
    ] {
        let err = client.call("analyze_image", json!({"path":path}), true);
        assert!(!err.to_string().contains("illisible"));
    }
    client.call("inspect_series", json!({"limit":101}), true);
    client.call("get_preview", json!({"path":"../hors.fits"}), true);
    client.call(
        "preview_processing",
        json!({"path":"lien.fits","processing":{"gradient":50}}),
        true,
    );
    client.call(
        "compare_previews",
        json!({"path":"ailleurs/hors.fits","b":{"stretch":true}}),
        true,
    );
}

#[test]
fn measurements_are_read_only_and_corrupt_frames_are_isolated() {
    let tmp = tempdir().unwrap();
    let image = hp_core::Image::from_planes(256, 256, 1, vec![0.12; 256 * 256]).unwrap();
    let mut bytes = Vec::new();
    hp_io::write_fits(
        &mut bytes,
        &image,
        &[("IMAGETYP", "'Light'"), ("EXPTIME", "60"), ("OBJECT", "'M51'")],
    )
    .unwrap();
    let file = tmp.path().join("M51.fit");
    fs::write(&file, &bytes).unwrap();
    fs::write(tmp.path().join("invalid.fits"), b"").unwrap();
    let mut client = Client::new(tmp.path());
    let image = client.call("analyze_image", json!({"path":"M51.fit"}), false);
    assert_eq!(image["analysis"]["width"], 256);
    assert!(image["referenceStars"]["medianFwhmPx"].is_null());
    assert!(image["gradient"]["possibleVignetting"].is_boolean());
    let frames = client.call("inspect_series", json!({}), false);
    assert_eq!(frames["pageSummary"]["exposureS"], 60.);
    assert_eq!(frames["pageSummary"]["lights"], 1);
    assert_eq!(frames["issues"][0]["path"], "invalid.fits");
    assert_eq!(fs::read(file).unwrap(), bytes);
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
}

#[test]
fn active_recipe_excludes_redo_previews_and_private_fields() {
    let tmp = tempdir().unwrap();
    let recipe = json!({"source":"/secret/source.fit","schema_version":2,"entries":[
        {"step":12,"action":"applied","process":"dust.v1","at":1,"duration_ms":42,"label":"secret",
         "previewSd":{"width":1,"height":1,"screenStretch":true,"dataUrl":"secret"},
         "params":{"file":"/secret/out","zones":[{"x":40,"y":44,"radius":31.5,"log_profile":"secret"}]}}
    ]});
    fs::write(tmp.path().join("M51.recette.json"), recipe.to_string()).unwrap();
    let mut manifest = json!({"states":[{"recipe":recipe,"stretched":false},
        {"recipe":{"source":"secret","entries":[]},"stretched":true}],"cursor":1,"step":3});
    let save = |m: &Value| {
        let mut bytes = b"HPROJ\x01\0\0".to_vec();
        let data = serde_json::to_vec(m).unwrap();
        bytes.extend((data.len() as u64).to_le_bytes());
        bytes.extend(data);
        bytes.extend(b"pixels non lus");
        fs::write(tmp.path().join("M51.hellophotons"), bytes).unwrap();
    };
    save(&manifest);
    let mut client = Client::new(tmp.path());
    for path in ["M51.hellophotons", "M51.recette.json"] {
        let result = client.call("read_recipe", json!({"path":path}), false);
        assert!(!result.to_string().contains("secret"));
        assert_eq!(result["entries"][0]["stepName"], "Retirer les poussières");
        assert_eq!(result["entries"][0]["settings"]["zones"][0]["outerRadiusPx"], 31.5);
    }
    for cursor in [0, 3] {
        manifest["cursor"] = json!(cursor);
        save(&manifest);
        client.call("read_recipe", json!({"path":"M51.hellophotons"}), true);
    }
}

fn preview_fixture(dir: &Path) -> Vec<u8> {
    let (w, h) = (320, 240);
    let data = (0..w * h)
        .map(|i| 0.02 + 0.005 * (i % w) as f32 / w as f32 + 0.00001 * (i * 17 % 19) as f32)
        .collect();
    let image = hp_core::Image::from_planes(w, h, 1, data).unwrap();
    let mut bytes = Vec::new();
    hp_io::write_fits(&mut bytes, &image, &[]).unwrap();
    fs::write(dir.join("test.fit"), &bytes).unwrap();
    bytes
}

// Décode les blocs MCP reçus comme le ferait un client multimodal.
fn previews(client: &mut Client, tool: &str, args: Value) -> (Value, Vec<Vec<u8>>) {
    let result = client.request("tools/call", json!({"name":tool,"arguments":args}));
    let metadata = &result["structuredContent"];
    assert_eq!(result["isError"], false, "{metadata}");
    assert_eq!(
        serde_json::from_str::<Value>(result["content"][0]["text"].as_str().unwrap()).unwrap(),
        *metadata
    );
    let blocks = &result["content"].as_array().unwrap()[1..];
    assert_eq!(blocks.len(), metadata["images"].as_array().unwrap().len());
    let images = blocks
        .iter()
        .map(|block| {
            assert_eq!(block["type"], "image");
            assert_eq!(block["mimeType"], "image/png");
            let bytes = STANDARD.decode(block["data"].as_str().unwrap()).unwrap();
            let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
            let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
            let frame = reader.next_frame(&mut pixels).unwrap();
            assert_eq!(frame.color_type, png::ColorType::Rgb);
            assert_eq!(metadata["width"], frame.width);
            assert_eq!(metadata["height"], frame.height);
            pixels
        })
        .collect();
    (metadata.clone(), images)
}

#[test]
fn png_views_share_the_source_scale_and_leave_it_intact() {
    let tmp = tempdir().unwrap();
    let bytes = preview_fixture(tmp.path());
    let mut client = Client::new(tmp.path());
    let base = json!({"path":"test.fit","view":{"maxSide":160}});
    let (info, source) = previews(&mut client, "get_preview", base.clone());
    assert_eq!(info["width"], 160);
    assert_eq!(info["height"], 120);
    assert_eq!(info["display"], "auto");
    assert_eq!(info["images"][0]["original"], true);
    let trial = json!({"gradient":85});
    let mut args = base.clone();
    args["processing"] = trial.clone();
    let (_, processed) = previews(&mut client, "preview_processing", args);
    let mut pair = base.clone();
    pair["b"] = trial.clone();
    let (summary, ab) = previews(&mut client, "compare_previews", pair.clone());
    assert_eq!(ab[0], source[0]);
    assert_eq!(ab[1], processed[0]);
    assert_ne!(ab[0], ab[1]);
    let changed = ab[0]
        .as_chunks::<3>()
        .0
        .iter()
        .zip(ab[1].as_chunks::<3>().0)
        .filter(|(p, q)| p != q)
        .count();
    assert_eq!(summary["displayDifference"]["changedPixels"], changed);
    pair["a"] = trial;
    let (same, aa) = previews(&mut client, "compare_previews", pair);
    assert_eq!(aa[0], aa[1]);
    assert_eq!(same["displayDifference"]["changedPixels"], 0);
    let (_, again) = previews(&mut client, "get_preview", base);
    assert_eq!(again, source);
    assert_eq!(fs::read(tmp.path().join("test.fit")).unwrap(), bytes);
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
}

#[test]
fn native_detail_matches_the_same_pixels_in_the_processed_full_frame() {
    let tmp = tempdir().unwrap();
    preview_fixture(tmp.path());
    let mut client = Client::new(tmp.path());
    let mut args = json!({"path":"test.fit","b":{"gradient":70,"stretch":true}});
    let (info, full) = previews(&mut client, "compare_previews", args.clone());
    assert_eq!(info["display"], "direct");
    args["view"] = json!({"region":{"x":165,"y":171,"width":79,"height":52},"maxSide":1024,"monochrome":true});
    let (info, tiles) = previews(&mut client, "compare_previews", args);
    assert_eq!(info["width"], 79);
    assert_eq!(info["height"], 52);
    for (frame, tile) in full.iter().zip(&tiles) {
        let expected: Vec<_> = (171..223)
            .flat_map(|y| &frame[(y * 320 + 165) * 3..(y * 320 + 244) * 3])
            .copied()
            .collect();
        assert_eq!(tile, &expected);
    }
}

#[test]
fn invalid_options_never_produce_a_misleading_preview() {
    let tmp = tempdir().unwrap();
    preview_fixture(tmp.path());
    let mut client = Client::new(tmp.path());
    for view in [
        json!({"region":{"x":318,"y":0,"width":3,"height":12}}),
        json!({"region":{"x":4,"y":0,"width":usize::MAX,"height":12}}),
        json!({"region":{"x":4,"y":0,"width":1,"height":0}}),
        json!({"maxSide":1025}),
        json!({"maxSide":0}),
    ] {
        client.call("get_preview", json!({"path":"test.fit","view":view}), true);
    }
    for p in [
        json!({}),
        json!({"gradient":101}),
        json!({"sharpen":101}),
        json!({"denoise":{"intensity":50,"protection":120}}),
        json!({"dust":{"ids":[]}}),
        json!({"dust":{"ids":[1,1]}}),
        json!({"dust":{"ids":[0]}}),
    ] {
        client.call("preview_processing", json!({"path":"test.fit","processing":p}), true);
    }
    client.call(
        "compare_previews",
        json!({"path":"test.fit","a":{"dust":{"ids":[1]}},"b":{"dust":{"ids":[1],"diffuse":true}}}),
        true,
    );
    client.call(
        "preview_processing",
        json!({"path":"test.fit","processing":{"stretch":true},"view":{"display":"linked"}}),
        true,
    );
}

#[test]
fn odd_rgb_frames_keep_their_edges_and_channels_in_xisf_and_tiff() {
    let tmp = tempdir().unwrap();
    let mut image = hp_core::Image::black(267, 243, 3).unwrap();
    for (i, v) in [0.25, 0.5, 0.75].into_iter().enumerate() {
        image.plane_mut(i).fill(v);
    }
    let mut xisf = vec![];
    hp_io::write_xisf(&mut xisf, &image, &[], Default::default()).unwrap();
    fs::write(tmp.path().join("rgb.xisf"), xisf).unwrap();
    let mut tif = std::io::Cursor::new(Vec::new());
    hp_io::write_tiff16(&mut tif, &image).unwrap();
    fs::write(tmp.path().join("rgb.tif"), tif.into_inner()).unwrap();
    let mut client = Client::new(tmp.path());
    for path in ["rgb.xisf", "rgb.tif"] {
        let mut args = json!({"path":path,"view":{"display":"direct","maxSide":64}});
        let (info, rgb) = previews(&mut client, "get_preview", args.clone());
        assert_eq!((info["width"].as_u64(), info["height"].as_u64()), (Some(64), Some(58)));
        assert!(
            rgb[0]
                .as_chunks::<3>()
                .0
                .iter()
                .all(|[r, g, b]| *r > 0 && r < g && g < b)
        );
        args["view"]["monochrome"] = json!(true);
        let (_, mono) = previews(&mut client, "get_preview", args);
        assert!(
            mono[0]
                .as_chunks::<3>()
                .0
                .iter()
                .all(|[r, g, b]| *r > 0 && r == g && g == b)
        );
    }
}

#[path = "../../../crates/hp-dust-detect/tests/common/mod.rs"]
mod common;

/// Les deux tests du compagnon Python, repris sur le serveur seul.
#[test]
fn dust_is_found_and_replayed_on_bayer_and_rgb_without_helper() {
    let tmp = tempdir().unwrap();
    let (w, h) = (common::W, common::H);
    let (clean, dusty) = common::scene(&[(500.0, 440.0, 60.0, 0.09)]);
    // Mosaïque RGGB lue dans la scène RVB.
    let mosaic = (0..w * h)
        .map(|i| dusty[[0, 1, 1, 2][(i / w % 2) * 2 + i % w % 2] * w * h + i])
        .collect();
    let mosaic = hp_core::Image::from_planes(w, h, 1, mosaic).unwrap();
    let rgb = hp_core::Image::from_planes(w, h, 3, dusty.clone()).unwrap();
    let write = |name: &str, image, keys: &[(&str, &str)]| {
        let mut bytes = vec![];
        if name.ends_with("xisf") {
            let keys: Vec<_> = keys.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            hp_io::write_xisf(&mut bytes, image, &keys, Default::default()).unwrap();
        } else {
            hp_io::write_fits(&mut bytes, image, keys).unwrap();
        }
        fs::write(tmp.path().join(name), &bytes).unwrap();
        bytes
    };
    let bayer = [("BAYERPAT", "'RGGB'")];
    let before = write("bayer.fits", &mosaic, &bayer);
    write("bayer.xisf", &mosaic, &bayer);
    write("rvb.fits", &rgb, &bayer);
    let mut client = Client::new(tmp.path());
    for (path, pattern) in [
        ("bayer.fits", json!("RGGB")),
        ("bayer.xisf", json!("RGGB")),
        ("rvb.fits", json!(null)),
    ] {
        let found = client.call("detect_dust", json!({"path":path}), false);
        assert_eq!(
            (&found["bayer"], &found["model"], &found["total"]),
            (&pattern, &json!("v5"), &json!(1)),
            "{found}"
        );
        let zone = &found["zones"][0];
        assert_eq!(zone["sign"], "bright");
        assert!((zone["x"].as_f64().unwrap() - 500.0).abs() < 3.0 && (zone["y"].as_f64().unwrap() - 440.0).abs() < 3.0);
        assert!(!found.to_string().contains("profile"), "les profils restent internes");
    }
    let view = json!({"region":{"x":400,"y":340,"width":200,"height":200}});
    let pair = json!({"path":"rvb.fits","b":{"dust":{"ids":[1]}},"view":view});
    let (summary, _) = previews(&mut client, "compare_previews", pair);
    assert!(
        summary["displayDifference"]["changedPixels"].as_u64().unwrap() > 5000,
        "{summary}"
    );
    client.call(
        "preview_processing",
        json!({"path":"rvb.fits","processing":{"dust":{"ids":[7]}}}),
        true,
    );
    // Ciel négatif : refus clair, le serveur reste disponible.
    let dark = clean.iter().map(|v| v - 0.5).collect();
    write(
        "negatif.fits",
        &hp_core::Image::from_planes(w, h, 3, dark).unwrap(),
        &[],
    );
    client.call("detect_dust", json!({"path":"negatif.fits"}), true);
    assert_eq!(fs::read(tmp.path().join("bayer.fits")).unwrap(), before);
}
