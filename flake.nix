{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    crane.url = "github:ipetkov/crane";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, crane, flake-utils, ... }:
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
        pkgs = nixpkgs.legacyPackages.${system};
        craneLib = crane.mkLib pkgs;

        assetFilter = path: type:
          (craneLib.filterCargoSources path type) ||
          (builtins.match ".*\\.(jpg|jpeg|png|ttf|otf)$" path != null);

        src = pkgs.lib.cleanSourceWith {
          src = ./.;
          filter = assetFilter;
        };
      in
    {
      packages.default = craneLib.buildPackage {
        inherit src;
      };
    }) // {
      # export the nixosModule
      nixosModules.default = nixosModule;
    };
}
