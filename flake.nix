{
  description = "Consulta GTFOBins desde la terminal";

  inputs.nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.xz";

  outputs =
    { self, nixpkgs }:
    let
      sistemas = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      paraCada = f: nixpkgs.lib.genAttrs sistemas (s: f nixpkgs.legacyPackages.${s});
    in
    {
      packages = paraCada (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "gtfoesc";
          version = (nixpkgs.lib.importTOML ./Cargo.toml).workspace.package.version;
          src = self;
          cargoLock.lockFile = ./Cargo.lock;
          # nixpkgs pide usar su AWS-LC en vez de compilar la que trae el crate.
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.aws-lc ];
          # Las pruebas abren conexiones locales, y el cliente pide certificados aunque no use TLS.
          nativeCheckInputs = [ pkgs.cacert ];
          meta = {
            description = "Consulta GTFOBins desde la terminal";
            license = nixpkgs.lib.licenses.gpl3Only;
            mainProgram = "gtfoesc";
          };
        };
      });

      devShells = paraCada (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];
          packages = [
            pkgs.clippy
            pkgs.rustfmt
          ];
        };
      });
    };
}
