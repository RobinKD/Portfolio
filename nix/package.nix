{
  lib,
  makeRustPlatform,
  buildNpmPackage,
  importNpmLock,
  nodejs_22,
  copyDesktopItems,
  makeDesktopItem,
  pkg-config,
  wrapGAppsHook3,
  writableTmpDirAsHomeHook,
  webkitgtk_4_1,
  toolchain,
}:
let
  inherit (lib) fileset;
  root = ../.;
  manifest = lib.importTOML ../Cargo.toml;
  config = lib.importJSON ../crates/app/tauri.conf.json;
  inherit (manifest.workspace.package) version;

  ui = buildNpmPackage {
    pname = "portfolio-ui";
    inherit version;
    src = fileset.toSource {
      root = ../ui;
      fileset = fileset.gitTracked ../ui;
    };
    nodejs = nodejs_22;
    # Both take the packages and their hashes from package-lock.json.
    npmDeps = importNpmLock { npmRoot = ../ui; };
    inherit (importNpmLock) npmConfigHook;
    installPhase = "cp -r dist $out";
  };

  rustPlatform = makeRustPlatform {
    cargo = toolchain;
    rustc = toolchain;
  };
in
rustPlatform.buildRustPackage {
  pname = "portfolio";
  inherit version;
  src = fileset.toSource {
    inherit root;
    fileset = fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../clippy.toml
      ../crates
    ];
  };
  cargoLock.lockFile = ../Cargo.lock;

  # What `tauri build` does: build the interface, then embed it. The SQLite of Cargo.lock is kept,
  # rather than the one of nixpkgs, so that every installation reads the file the same way.
  preBuild = ''
    mkdir ui && cp -r ${ui} ui/dist
    export LIBSQLITE3_SYS_USE_PKG_CONFIG=0
  '';
  buildFeatures = [ "custom-protocol" ];
  cargoBuildFlags = [
    "--package=portfolio-app"
    "--bin=portfolio"
  ];
  cargoTestFlags = [ "--workspace" ];

  nativeBuildInputs = [
    copyDesktopItems
    pkg-config
    wrapGAppsHook3
  ];
  buildInputs = [ webkitgtk_4_1 ];
  nativeCheckInputs = [ writableTmpDirAsHomeHook ];

  desktopItems = [
    # Same content as the one Tauri generates for the AppImage.
    (makeDesktopItem {
      name = "portfolio";
      desktopName = config.productName;
      comment = config.bundle.shortDescription;
      exec = "portfolio";
      icon = "portfolio";
      startupWMClass = "portfolio";
      categories = [
        "Office"
        "Finance"
      ];
    })
  ];
  postInstall = ''
    icons=$out/share/icons/hicolor
    install -Dm644 crates/app/icons/icon.svg $icons/scalable/apps/portfolio.svg
    install -Dm644 crates/app/icons/32x32.png $icons/32x32/apps/portfolio.png
    install -Dm644 crates/app/icons/128x128.png $icons/128x128/apps/portfolio.png
    install -Dm644 crates/app/icons/128x128@2x.png $icons/256x256/apps/portfolio.png
  '';

  meta = {
    description = "Personal, serverless portfolio tracker";
    homepage = "https://github.com/RobinKD/portfolio";
    mainProgram = "portfolio";
    platforms = lib.platforms.linux;
  };
}
