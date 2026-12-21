pub(crate) fn asset(path: &str) -> Option<(&'static str, &'static str)> {
    Some(match path {
        "/" | "/index.html" => ("text/html", include_str!("../../../web/gateway.html")),
        "/gateway.js" => ("text/javascript", include_str!("../../../web/gateway.js")),
        "/map.js" => ("text/javascript", include_str!("../../../web/map.js")),
        "/map-tiles.js" => ("text/javascript", include_str!("../../../web/map-tiles.js")),
        "/camera.js" => ("text/javascript", include_str!("../../../web/camera.js")),
        "/camera-frame.js" => (
            "text/javascript",
            include_str!("../../../web/camera-frame.js"),
        ),
        "/camera-gl.js" => ("text/javascript", include_str!("../../../web/camera-gl.js")),
        "/camera-atlas.json" => (
            "application/json",
            include_str!("../../../web/camera-atlas.json"),
        ),
        "/views.js" => ("text/javascript", include_str!("../../../web/views.js")),
        "/format.js" => ("text/javascript", include_str!("../../../web/format.js")),
        "/style.css" => ("text/css", include_str!("../../../web/style.css")),
        "/console.css" => ("text/css", include_str!("../../../web/console.css")),
        _ => return None,
    })
}

/// The block atlas of the camera page, the only binary asset.
pub(crate) const CAMERA_ATLAS: &[u8] = include_bytes!("../../../web/camera-atlas.png");
