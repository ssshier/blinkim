import PhotosUI
import SwiftUI
import UniformTypeIdentifiers
#if canImport(UIKit)
import UIKit

public struct BlinkDocumentPicker: UIViewControllerRepresentable {
    let types: [UTType]
    let allowsMultiple: Bool
    let onPick: ([URL]) -> Void

    public init(types: [UTType] = [.item], allowsMultiple: Bool = true, onPick: @escaping ([URL]) -> Void) {
        self.types = types
        self.allowsMultiple = allowsMultiple
        self.onPick = onPick
    }

    public func makeCoordinator() -> Coordinator {
        Coordinator(onPick: onPick)
    }

    public func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: false)
        picker.allowsMultipleSelection = allowsMultiple
        picker.delegate = context.coordinator
        return picker
    }

    public func updateUIViewController(_ uiViewController: UIDocumentPickerViewController, context: Context) {}

    public final class Coordinator: NSObject, UIDocumentPickerDelegate {
        let onPick: ([URL]) -> Void
        init(onPick: @escaping ([URL]) -> Void) { self.onPick = onPick }

        public func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
            onPick(urls)
        }
    }
}
#endif

private struct BlinkPickedMovieFile: Transferable {
    let url: URL
    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .movie) { received in
            let ext = received.file.pathExtension.isEmpty ? "mov" : received.file.pathExtension
            let dst = FileManager.default.temporaryDirectory
                .appendingPathComponent("media_\(UUID().uuidString).\(ext)")
            try FileManager.default.copyItem(at: received.file, to: dst)
            return Self(url: dst)
        }
    }
}

private struct BlinkPickedImageFile: Transferable {
    let url: URL
    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .image) { received in
            let ext = received.file.pathExtension.isEmpty ? "jpg" : received.file.pathExtension
            let dst = FileManager.default.temporaryDirectory
                .appendingPathComponent("media_\(UUID().uuidString).\(ext)")
            try FileManager.default.copyItem(at: received.file, to: dst)
            return Self(url: dst)
        }
    }
}

/// Loads a `PhotosPickerItem` into a temporary file while preserving its real media extension
/// (`.mov`, `.mp4`, `.heic`, `.png`, `.jpg`, etc.). Returns `nil` if loading fails.
public func loadBlinkPickedMediaURL(from item: PhotosPickerItem, prefix: String = "media") async -> URL? {
    let isMovie = item.supportedContentTypes.contains {
        $0.conforms(to: .movie) || $0.conforms(to: .audiovisualContent)
    }
    let preferredExt = item.supportedContentTypes
        .compactMap { $0.preferredFilenameExtension }
        .first ?? (isMovie ? "mov" : "jpg")

    if isMovie {
        if let movie = try? await item.loadTransferable(type: BlinkPickedMovieFile.self) {
            return renameTempPickedFile(movie.url, prefix: prefix, fallbackExt: preferredExt)
        }
    } else if let image = try? await item.loadTransferable(type: BlinkPickedImageFile.self) {
        return renameTempPickedFile(image.url, prefix: prefix, fallbackExt: preferredExt)
    }

    guard let data = try? await item.loadTransferable(type: Data.self) else { return nil }
    let tmp = FileManager.default.temporaryDirectory
        .appendingPathComponent("\(prefix)_\(UUID().uuidString).\(preferredExt)")
    do {
        try data.write(to: tmp)
        return tmp
    } catch {
        return nil
    }
}

private func renameTempPickedFile(_ url: URL, prefix: String, fallbackExt: String) -> URL {
    let ext = url.pathExtension.isEmpty ? fallbackExt : url.pathExtension
    let dst = FileManager.default.temporaryDirectory
        .appendingPathComponent("\(prefix)_\(UUID().uuidString).\(ext)")
    do {
        try FileManager.default.moveItem(at: url, to: dst)
        return dst
    } catch {
        return url
    }
}
