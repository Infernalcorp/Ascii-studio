//! Iconos SVG monocromos (trazo actual, estilo Lucide).

pub fn svg(name: &str) -> String {
    let body = match name {
        "move" => "M12 2v20M2 12h20M9 5l3-3 3 3M9 19l3 3 3-3M5 9l-3 3 3 3M19 9l3 3-3 3",
        "pencil" => "M4 20l4.5-1L20 7.5a2.5 2.5 0 0 0-3.5-3.5L5 15.5 4 20zM14 5l5 5",
        "eraser" => "M9 20H5l-3-3 9-9 7 7-5 5H9zM12 10l3 3",
        "fill" => "M4 12l7-7 8 8-7 7a2 2 0 0 1-2.8 0L4 14.8A2 2 0 0 1 4 12zM13 5L9 9M20 17a2 2 0 1 1-4 0c0-1.4 2-3.6 2-3.6s2 2.2 2 3.6z",
        "gradient" => "M4 4h16v16H4zM4 9l5-5M4 15l11-11M4 21L21 4M9 21L21 9M15 21l6-6",
        "text" => "M5 6V4h14v2M12 4v16M9 20h6",
        "shape" => "M3 4h7v7H3zM17.5 3L21 10h-7zM13 20a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7z",
        "marquee" => "M3 3h6M15 3h6M21 3v6M21 15v6M21 21h-6M9 21H3M3 21v-6M3 9V3",
        "lasso" => "M12 4c5 0 9 3.6 9 8s-4 8-9 8c-1.4 0-2.7-.2-3.9-.6M8 20c0 1.6 1.8 3 4 3s4-1.4 4-3M6 17.5C4.8 16.2 4 14.7 4 13",
        "wand" => "M4 20L15 9M14 3l1.2 3.3L18.5 7.5l-3.3 1.2L14 12l-1.2-3.3L9.5 7.5l3.3-1.2L14 3zM19 13l.7 2 2 .7-2 .7-.7 2-.7-2-2-.7 2-.7.7-2z",
        "object" => "M4 8V4h4M20 8V4h-4M4 16v4h4M20 16v4h-4M9 9h6v6H9z",
        "eyedropper" => "M2 22l1-1h3l9-9M3 21v-3l9-9M15 6l3 3M14 7l6-6 3 3-6 6-3-3z",
        "hand" => "M18 11V6a2 2 0 0 0-4 0v5M14 10V4a2 2 0 0 0-4 0v6M10 10.5V6a2 2 0 1 0-4 0v8M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2a8 8 0 0 1-8-8v-1a2 2 0 0 1 4 0",
        "zoom" => "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM21 21l-4.3-4.3M8 11h6M11 8v6",
        "shortcuts" => "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M19 10h.01M7 14h10",
        "swap" => "M7 4l-3 3 3 3M4 7h16M17 20l3-3-3-3M20 17H4",
        "rotate" => "M21 12a9 9 0 1 1-3-6.7M21 3v6h-6",
        "timeline" => "M3 6h18M3 12h18M3 18h18M7 4v4M14 10v4M10 16v4",
        "assets" => "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM16 13v7M13 16h7",
        "keyframe" => "M12 3l9 9-9 9-9-9z",
        "duplicate" => "M9 9h11v11H9zM4 15V4h11",
        "globe" => "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM2 12h20M12 2c3 3.5 3 16.5 0 20M12 2c-3 3.5-3 16.5 0 20",
        "vector" => "M4 4h4v4H4zM16 16h4v4h-4zM8 6h8M6 8v8M18 8v8M8 18h8",
        "terminal" => "M4 4h16v16H4zM8 9l3 3-3 3M13 15h4",
        "save" => "M5 3h11l3 3v15H5zM8 3v6h7V3M8 14h8v7H8z",
        "grip" => "M9 5h.01M9 12h.01M9 19h.01M15 5h.01M15 12h.01M15 19h.01",
        "scissors" => "M6 3l12 12M18 3L6 15M7 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM17 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z",
        "dock" => "M3 4h18v16H3zM9 4v16",
        "float" => "M4 4h10v10H4zM10 10h10v10H10z",
        "expand" => "M6 6l6 6-6 6M13 6l6 6-6 6",
        "collapse" => "M11 6l-6 6 6 6M18 6l-6 6 6 6",
        "check" => "M4 12l5 5L20 6",
        "zoom-in" => "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM21 21l-4.3-4.3M8 11h6M11 8v6",
        "zoom-out" => "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM21 21l-4.3-4.3M8 11h6",
        "layers" => "m12 2 9 5-9 5-9-5 9-5ZM3 12l9 5 9-5M3 17l9 5 9-5",
        "sliders" => "M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6",
        "history" => "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 2",
        "download" => "M12 3v12M7 10l5 5 5-5M4 21h16",
        "plus" => "M12 5v14M5 12h14",
        "copy" => "M8 8h12v12H8zM4 16V4h12",
        "trash" => "M3 6h18M8 6V3h8v3M6 6l1 15h10l1-15M10 10v7M14 10v7",
        "eye" => "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12ZM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z",
        "eye-off" => "M3 3l18 18M10.6 10.6a3 3 0 0 0 4.2 4.2M9.9 5.2A10.4 10.4 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.2 4M6.1 6.1C3.5 8 2 12 2 12s3.5 7 10 7a10 10 0 0 0 4-.8",
        "lock" => "M6 11h12v10H6zM9 11V7a3 3 0 0 1 6 0v4",
        "unlock" => "M6 11h12v10H6zM9 11V7a3 3 0 0 1 5.8-1",
        "merge" => "M12 3v18M7 8l5-5 5 5M7 16l5 5 5-5",
        "flatten" => "M4 4h16v16H4zM4 9h16M9 9v11",
        "up" => "M12 19V5M5 12l7-7 7 7",
        "down" => "M12 5v14M19 12l-7 7-7-7",
        "grid" => "M3 3h18v18H3zM3 9h18M3 15h18M9 3v18M15 3v18",
        "ruler" => "M3 15 15 3l6 6L9 21l-6-6ZM7 11l2 2M10 8l2 2M13 5l2 2",
        "checker" => "M3 3h6v6H3zM15 3h6v6h-6zM9 9h6v6H9zM3 15h6v6H3zM15 15h6v6h-6z",
        "fit" => "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5",
        "image" => "M3 3h18v18H3zM8.5 10a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3ZM21 16l-5-5-9 9",
        "film" => "M4 3h16v18H4zM4 8h16M4 16h16M8 3v18M16 3v18",
        "play" => "M7 4l13 8-13 8V4Z",
        "pause" => "M8 4v16M16 4v16",
        "stop" => "M6 6h12v12H6z",
        "undo" => "M9 14 4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3",
        "redo" => "m15 14 5-5-5-5M20 9H10a6 6 0 0 0 0 12h3",
        "close" => "M6 6l12 12M18 6 6 18",
        "menu" => "M3 6h18M3 12h18M3 18h18",
        "sparkles" => "M12 3l1.5 4.5L18 9l-4.5 1.5L12 15l-1.5-4.5L6 9l4.5-1.5L12 3ZM19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8L19 15Z",
        "file" => "M14 2H6v20h12V6l-4-4ZM14 2v4h4",
        "info" => "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20ZM12 16v-4M12 8h.01",
        _ => "M4 4h16v16H4z",
    };
    format!(
        "<svg viewBox=\"0 0 24 24\" width=\"100%\" height=\"100%\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"{body}\"/></svg>"
    )
}

pub fn logo_ascii() -> &'static str {
    r"    ___   _____ _______ ____
   /   | / ___//  _/  _/ /  __ \
  / /| | \__ \ / / / // / /_/ /
 / ___ |___/ // // // / ____/
/_/  |_/____/___/___/_/_/    "
}
