{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    systems.url = "github:nix-systems/default";
  };

  outputs = { nixpkgs, systems, ... }:
    let
      eachSystem = nixpkgs.lib.genAttrs (import systems);
      pkgsFor = nixpkgs.legacyPackages;
    in {
      devShells = eachSystem (system:
        let
          pkgs = pkgsFor.${system};

          runtimeLibraries = with pkgs; [
            libxkbcommon

            # OpenGL / EGL
            libGL
            libglvnd

            # Wayland
            wayland

            # X11
            xorg.libX11
            xorg.libXcursor
            xorg.libXi
            xorg.libXrandr
          ];
        in {
          default = pkgs.mkShell {
            nativeBuildInputs = with pkgs; [
              cargo
              rustc
              pkg-config
            ];

            env.LD_LIBRARY_PATH =
              nixpkgs.lib.makeLibraryPath runtimeLibraries;
          };
        });
    };
}
