{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    systems.url = "github:nix-systems/default";

    nixpkgs-hdf5.url = "git+https://github.com/NixOS/nixpkgs?ref=nixos-22.11";

    self.submodules = true;
  };
  
  outputs = { nixpkgs, nixpkgs-hdf5, systems, ... }:
    let
      eachSystem = nixpkgs.lib.genAttrs (import systems);
      pkgsFor = nixpkgs.legacyPackages;
    in {
      packages = nixpkgs.lib.genAttrs [
        "x86_64-linux"
        "aarch64-linux"
      ] (system:
        let 
          pkgs = pkgsFor.${system};

          oldpkgs = import nixpkgs-hdf5 {
            inherit system;
          };

          hdf5Root = pkgs.symlinkJoin {
            name = "hdf5-root";
            paths = [
              oldpkgs.hdf5
              oldpkgs.hdf5.dev
            ];
          };

          runtimeLibraries = with pkgs; [
            libxkbcommon

            # OpenGL / EGL
            libGL
            libglvnd

            # Wayland
            wayland

            # X11
            libx11
            libxcursor
            libxi
            libxrandr

            oldpkgs.hdf5
          ];
        in rec {
          mvier = pkgs.rustPlatform.buildRustPackage {
            pname = "mvier";
            version = "0.1.0";

            src = pkgs.lib.cleanSource ./.;

            cargoLock.lockFile = ./Cargo.lock;

            nativeBuildInputs = [
              pkgs.pkg-config
              pkgs.makeWrapper
            ];

            buildInputs = [ hdf5Root ];

            env.HDF5_DIR = "${hdf5Root}";

            postFixup = ''
              wrapProgram "$out/bin/mvier" \
              --prefix LD_LIBRARY_PATH : \
              "${pkgs.lib.makeLibraryPath runtimeLibraries}"
            '';

            meta = {
              mainProgram = "mvier";
              platforms = pkgs.lib.platforms.linux;
            };
          };
          default = mvier;
        }
      );

      devShells = eachSystem (system:
        let
          pkgs = pkgsFor.${system};

          oldpkgs = import nixpkgs-hdf5 {
            inherit system;
          };

          hdf5Root = pkgs.symlinkJoin {
            name = "hdf5-root";
            paths = [
              oldpkgs.hdf5
              oldpkgs.hdf5.dev
            ];
          };

          runtimeLibraries = with pkgs; [
            libxkbcommon

            # OpenGL / EGL
            libGL
            libglvnd

            # Wayland
            wayland

            # X11
            libx11
            libxcursor
            libxi
            libxrandr

            oldpkgs.hdf5
          ];
        in {
          default = pkgs.mkShell {
            nativeBuildInputs = [
              pkgs.cargo
              pkgs.rustc
              pkgs.pkg-config
              pkgs.gfortran
              pkgs.cmake
            ];

            buildInputs = [
              hdf5Root
            ];

            CMAKE_POLICY_VERSION_MINIMUM = "3.5";

            env = {
              LD_LIBRARY_PATH =
                nixpkgs.lib.makeLibraryPath runtimeLibraries;

              HDF5_DIR = hdf5Root;
            };
          };
        });
    };
}
