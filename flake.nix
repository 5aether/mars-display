{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs?ref=nixos-26.05";
    crane.url = "github:ipetkov/crane";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay.url = "github:oxalica/rust-overlay";
  };

  outputs = { self, nixpkgs, crane, flake-utils, rust-overlay, ... }:
    let
      # nixosModule
      nixosModule = { config, lib, pkgs, ... }:
        let
          cfg = config.programs.mars;
        in
        {
          options.programs.mars = {
            enable = lib.mkEnableOption "Mars Display";

            systemdService = lib.mkOption {
              type = lib.types.bool;
              default = false;
              description = "Enable background systemd user service";
            };
          };

          config = lib.mkIf cfg.enable (lib.mkMerge [
            {
              # install binary
              environment.systemPackages = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];

              # udev rule to get it working without sudo
              services.udev.extraRules = ''
                SUBSYSTEM=="usb", ATTR{idVendor}=="33c3", ATTR{idProduct}=="f101", MODE="0666"
              '';
            }

            (lib.mkIf cfg.systemdService {
              # systemd-service
              systemd.user.services.mars = {
                description = "Mars Display";
                wantedBy = [ "graphical-session.target" ];
                partOf = [ "graphical-session.target" ];
                after = [ "graphical-session.target" ];
                requisite = [ "graphical-session.target" ];
                serviceConfig = {
                  Type = "simple";
                  ExecStart = "${self.packages.${pkgs.system}.default}/bin/mars";
                  Restart = "always";
                };
              };
            })
          ]);
        };
    in
    # compile-time
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ rust-overlay.overlays.default ];
        };
        toolchain = pkgs.rust-bin.nightly.latest.default;
        craneLib = (crane.mkLib pkgs).overrideToolchain toolchain;

        src = pkgs.lib.cleanSourceWith {
          src = ./.;
          filter = craneLib.filterCargoSources;
        };
      in
    {
              packages.default = craneLib.buildPackage {
          inherit src;
          nativeBuildInputs = with pkgs; [
            pkg-config
            makeWrapper
            autoPatchelfHook
          ];
          buildInputs = with pkgs; [
            fontconfig
            wayland
            libxkbcommon
            libxcb
            vulkan-headers
            vulkan-loader
            libx11
            libxcursor
            libxrandr
            libxi
            glib
            gtk3
            curl
            ffmpeg
          ];
          postInstall = ''
            for bin in $out/bin/*; do
              wrapProgram "$bin" \
                --prefix LD_LIBRARY_PATH : "${pkgs.lib.makeLibraryPath (with pkgs; [ wayland libxkbcommon libxcb vulkan-loader libx11 libxcursor libxrandr libxi fontconfig glib gtk3 ]) }" \
                --prefix PATH : "${pkgs.lib.makeBinPath (with pkgs; [ curl ffmpeg ]) }"
            done
          '';
        };
    }) // {
      # export the nixosModule
      nixosModules.default = nixosModule;
    };
}
