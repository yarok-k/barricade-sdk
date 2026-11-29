{ lib, rustPlatform }:

let
  sdkHash = "sha256-QnQG1+DqCy2PvcQMxaM8tNICCLXdb0J6xFq4D1RcWvk=";
in
rustPlatform.buildRustPackage {
  pname = "barricade-sdk";
  version = "0.1.0";
  src = ./.;

  cargoLock = {
    lockFile = ./Cargo.lock;
    outputHashes = {
      # сюда при необходимости добавляются git-зависимости самого barricade-sdk
    };
  };

  passthru = {
    inherit sdkHash;
  };
}
