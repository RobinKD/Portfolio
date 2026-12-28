{
  lib,
  makeRustPlatform,
  buildNpmPackage,
  importNpmLock,
  nodejs_22,
  dbus,
  copyDesktopItems,
  makeDesktopItem,
  pkg-config,
  wrapGAppsHook3,
  writableTmpDirAsHomeHook,
  webkitgtk_4_1,
  tzdata,
  toolchain,
  # Configuration over tauri.conf.json, for the pre-releases.
  overlay ? null,
}:
let
  inherit (lib) fileset;
  root = ../.;
  manifest = lib.importTOML ../Cargo.toml;
  config = lib.recursiveUpdate (lib.importJSON ../crates/app/tauri.conf.json) (
    lib.optionalAttrs (overlay != null) (lib.importJSON overlay)
  );
  name = config.mainBinaryName or "portfolio";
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
  pname = name;
  inherit version;
  src = fileset.toSource {
    inherit root;
    fileset = fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../clippy.toml
      ../crates
      ../docs/exemples
    ];
  };
  cargoLock.lockFile = ../Cargo.lock;

  # What `tauri build` does: build the interface, then embed it. The SQLite of Cargo.lock is kept,
  # rather than the one of nixpkgs, so that every installation reads the file the same way.
  preBuild = ''
    mkdir ui && cp -r ${ui} ui/dist
    export LIBSQLITE3_SYS_USE_PKG_CONFIG=0 AWS_LC_SYS_USE_SYSTEM=0
  ''
  + lib.optionalString (overlay != null) ''
    # The variable `tauri build --config` sets.
    export TAURI_CONFIG="$(cat ${overlay})"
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
  nativeCheckInputs = [
    dbus # A private one, for the tests of the notifications.
    writableTmpDirAsHomeHook
  ];
  preCheck = "export TZDIR=${tzdata}/share/zoneinfo"; # Time zones of the exchanges.

  desktopItems = [
    # Same content as the one Tauri generates for the AppImage.
    (makeDesktopItem {
      inherit name;
      desktopName = config.productName;
      comment = config.bundle.shortDescription;
      exec = name;
      icon = name;
      startupWMClass = name;
      categories = [
        "Office"
        "Finance"
      ];
    })
  ];
  postInstall = ''
    ${lib.optionalString (name != "portfolio") "mv $out/bin/portfolio $out/bin/${name}"}
    icons=$out/share/icons/hicolor
    install -Dm644 crates/app/icons/icon.svg $icons/scalable/apps/${name}.svg
    install -Dm644 crates/app/icons/32x32.png $icons/32x32/apps/${name}.png
    install -Dm644 crates/app/icons/128x128.png $icons/128x128/apps/${name}.png
    install -Dm644 crates/app/icons/128x128@2x.png $icons/256x256/apps/${name}.png
  '';

  meta = {
    description = "Personal, serverless portfolio tracker";
    homepage = "https://github.com/RobinKD/portfolio";
    mainProgram = name;
    platforms = lib.platforms.linux;
  };
}
