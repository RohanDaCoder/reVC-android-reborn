#ifndef __GTA_RUSTLOADER_H__
#define __GTA_RUSTLOADER_H__

// Rust-backed replacement for CFileLoader::LoadLevel. Only defined when
// the Rust loader is linked in (REVC_RUST_FILELOADER); see RustLoader.cpp
// and rust/ in the repository root.

void RustLoadLevel(const char *filename);

#endif // __GTA_RUSTLOADER_H__
