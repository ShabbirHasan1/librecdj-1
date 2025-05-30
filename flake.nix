{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs?ref=06d97499a426b5ccf87461a281889e64503cc017";
    flake-utils.url = "github:numtide/flake-utils";
  };


  outputs = { self, nixpkgs, flake-utils, ... }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
        buildDependencies = with pkgs; [
            trunk          
        ];
        packageDependencies = with pkgs; [
            # misc. libraries
            pkg-config

            # GUI libs
            libxkbcommon
            libGL
            fontconfig

            # wayland libraries
            wayland

            # x11 libraries
            xorg.libXcursor
            xorg.libXrandr
            xorg.libXi
            xorg.libX11

            # equis specific
            jack2
          
        ];
        devDependencies = with pkgs; [
            rustup
        ];
      in with pkgs; {
        packages.default = let 
            manifest = (pkgs.lib.importTOML ./crates/gui/Cargo.toml).package;
          in pkgs.rustPlatform.buildRustPackage rec {
            pname = manifest.name;
            version = manifest.version;
            cargoLock = {
              lockFile = ./Cargo.lock; 
              allowBuiltinFetchGit = true;
            };
            src = pkgs.lib.cleanSource ./.;

            nativeBuildInputs = with pkgs; [
                    pkg-config
                    makeWrapper
            ];
            buildInputs = buildDependencies ++ packageDependencies;
            postFixup = ''
              mv $out/bin/gui $out/bin/librecdj
              patchelf $out/bin/librecdj \
                --add-rpath ${pkgs.lib.makeLibraryPath packageDependencies}
              wrapProgram $out/bin/librecdj \
                --prefix LD_PRELOAD ${pkgs.lib.makeLibraryPath packageDependencies}
            '';

        };

        devShells.default = mkShell rec {
          buildInputs = buildDependencies ++ packageDependencies ++ devDependencies;

          LD_LIBRARY_PATH = "${lib.makeLibraryPath buildInputs}";
        };
      });
}
