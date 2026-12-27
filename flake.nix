{
  description = "Personal, serverless portfolio tracker for Linux and Android";

  inputs = {
    nixpkgs.url = "https://channels.nixos.org/nixos-26.11/nixexprs.tar.xz";
    # A nixpkgs release never has the newest Rust: this provides the one of rust-toolchain.toml.
    rust-overlay = {
      url = "git+https://github.com/oxalica/rust-overlay?ref=master&shallow=1";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      inherit (nixpkgs) lib;
      eachSystem =
        output:
        lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (
          system: output (nixpkgs.legacyPackages.${system}.extend rust-overlay.overlays.default)
        );
      toolchain = pkgs: pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
    in
    {
      packages = eachSystem (pkgs: {
        default = pkgs.callPackage ./nix/package.nix { toolchain = toolchain pkgs; };
        # The application of the pre-releases, next to the normal one and with its own data.
        portfolio-dev = pkgs.callPackage ./nix/package.nix {
          toolchain = toolchain pkgs;
          overlay = ./crates/app/tauri.dev.conf.json;
        };
      });

      apps = eachSystem (pkgs: {
        default = {
          type = "app";
          program = lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.default;
          meta.description = "Start the portfolio tracker";
        };
      });

      # The package runs the tests of the Rust code while it is built.
      checks = eachSystem (
        pkgs:
        let
          package = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
        in
        {
          inherit package;
          starts = pkgs.callPackage ./nix/starts.nix { portfolio = package; };
          dev-starts = pkgs.callPackage ./nix/starts.nix {
            portfolio = self.packages.${pkgs.stdenv.hostPlatform.system}.portfolio-dev;
          };
        }
      );

      devShells = eachSystem (pkgs: {
        default = pkgs.mkShell {
          packages = [
            (toolchain pkgs)
            pkgs.actionlint
            pkgs.cargo-deny
            pkgs.nodejs_22
            pkgs.pkg-config
            pkgs.wrapGAppsHook3
          ];
          buildInputs = [ pkgs.webkitgtk_4_1 ];
          # The Tauri CLI installed by npm looks for this library in the usual folders.
          LD_LIBRARY_PATH = lib.makeLibraryPath [ pkgs.xz ];
        };
      });

      formatter = eachSystem (pkgs: pkgs.nixfmt);
    };
}
