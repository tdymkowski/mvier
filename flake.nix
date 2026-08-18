{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    systems.url = "github:nix-systems/default";

    nixpkgs-hdf5.url = "git+https://github.com/NixOS/nixpkgs?ref=nixos-22.11";
  };

  outputs = { nixpkgs, nixpkgs-hdf5, systems, ... }:
    let
      eachSystem = nixpkgs.lib.genAttrs (import systems);
      pkgsFor = nixpkgs.legacyPackages;
    in {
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
            ];

            buildInputs = [
              hdf5Root
            ];

            env = {
              LD_LIBRARY_PATH =
                nixpkgs.lib.makeLibraryPath runtimeLibraries;

              HDF5_DIR = hdf5Root;
            };
          };
        });
    };
}
