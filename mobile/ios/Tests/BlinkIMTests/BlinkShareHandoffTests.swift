import XCTest
@testable import BlinkIM

final class BlinkShareHandoffTests: XCTestCase {
    private var tempRoot: URL!

    override func setUp() {
        super.setUp()
        tempRoot = FileManager.default.temporaryDirectory
            .appendingPathComponent("blink-share-tests-\(UUID().uuidString)", isDirectory: true)
        try? FileManager.default.createDirectory(at: tempRoot, withIntermediateDirectories: true)
    }

    override func tearDown() {
        if let tempRoot {
            try? FileManager.default.removeItem(at: tempRoot)
        }
        super.tearDown()
    }

    func testBuildAndParseShareURLRoundTripAndRejectsTraversal() {
        let batchId = "batch-1234-ABCD"
        let url = BlinkShareQueue.buildShareURL(batchId: batchId)
        XCTAssertEqual(url?.absoluteString, "blinkim://share?batch=batch-1234-ABCD")
        XCTAssertEqual(url.flatMap { BlinkShareQueue.parseBatchId(from: $0) }, batchId)

        var badScheme = URLComponents()
        badScheme.scheme = "other"
        badScheme.host = "share"
        badScheme.queryItems = [URLQueryItem(name: "batch", value: "abc")]
        XCTAssertNil(badScheme.url.flatMap { BlinkShareQueue.parseBatchId(from: $0) })

        var badHost = URLComponents()
        badHost.scheme = "blinkim"
        badHost.host = "other"
        badHost.queryItems = [URLQueryItem(name: "batch", value: "abc")]
        XCTAssertNil(badHost.url.flatMap { BlinkShareQueue.parseBatchId(from: $0) })

        var traversal = URLComponents()
        traversal.scheme = "blinkim"
        traversal.host = "share"
        traversal.queryItems = [URLQueryItem(name: "batch", value: "../etc/passwd")]
        XCTAssertNil(traversal.url.flatMap { BlinkShareQueue.parseBatchId(from: $0) })

        var empty = URLComponents()
        empty.scheme = "blinkim"
        empty.host = "share"
        empty.queryItems = [URLQueryItem(name: "batch", value: "")]
        XCTAssertNil(empty.url.flatMap { BlinkShareQueue.parseBatchId(from: $0) })
    }

    func testQueueSaveLoadLatestAndPruneStaleBatches() throws {
        let oldBatchId = "old-batch"
        let oldFiles = BlinkShareQueue.filesDirectory(batchId: oldBatchId, baseURL: tempRoot)
        try Data("stale".utf8).write(to: oldFiles.appendingPathComponent("old.txt"))
        let staleManifest = BlinkShareManifest(
            batchId: oldBatchId,
            createdAtEpochMs: Int64((Date().timeIntervalSince1970 - 7200) * 1000),
            mode: .quickDrop,
            targetDeviceIdHex: "aabbccdd",
            items: [BlinkShareItemMeta(fileName: "old.txt", byteSize: 5, kind: .file)],
            textContent: nil
        )
        try BlinkShareQueue.saveManifest(staleManifest, baseURL: tempRoot)

        let freshBatchId = "fresh-batch"
        let freshFiles = BlinkShareQueue.filesDirectory(batchId: freshBatchId, baseURL: tempRoot)
        try Data("hello world".utf8).write(to: freshFiles.appendingPathComponent("note.png"))
        let freshManifest = BlinkShareManifest(
            batchId: freshBatchId,
            createdAtEpochMs: Int64(Date().timeIntervalSince1970 * 1000),
            mode: .myDevices,
            targetDeviceIdHex: nil,
            items: [BlinkShareItemMeta(fileName: "note.png", byteSize: 11, kind: .image)],
            textContent: "LAN shared snippet"
        )
        try BlinkShareQueue.saveManifest(freshManifest, baseURL: tempRoot)

        let latest = BlinkShareQueue.loadLatestPendingBatch(baseURL: tempRoot)
        XCTAssertEqual(latest?.manifest.batchId, freshBatchId)
        XCTAssertEqual(latest?.fileURLs.count, 1)
        XCTAssertEqual(latest?.manifest.textContent, "LAN shared snippet")

        BlinkShareQueue.pruneStaleBatches(olderThanSeconds: 3600, baseURL: tempRoot)
        XCTAssertNil(BlinkShareQueue.loadBatch(batchId: oldBatchId, baseURL: tempRoot))
        XCTAssertNotNil(BlinkShareQueue.loadBatch(batchId: freshBatchId, baseURL: tempRoot))
    }

    func testMarkBatchConsumedPreventsDuplicateLoadWhileKeepingFiles() throws {
        let batchId = "consumed-batch"
        let filesDir = BlinkShareQueue.filesDirectory(batchId: batchId, baseURL: tempRoot)
        let stagedFile = filesDir.appendingPathComponent("video.mp4")
        try Data("video-bytes".utf8).write(to: stagedFile)
        let manifest = BlinkShareManifest(
            batchId: batchId,
            mode: .quickDrop,
            targetDeviceIdHex: "01020304",
            items: [BlinkShareItemMeta(fileName: "video.mp4", byteSize: 11, kind: .video)],
            textContent: nil
        )
        try BlinkShareQueue.saveManifest(manifest, baseURL: tempRoot)

        XCTAssertNotNil(BlinkShareQueue.loadBatch(batchId: batchId, baseURL: tempRoot))
        BlinkShareQueue.markBatchConsumed(batchId: batchId, baseURL: tempRoot)

        XCTAssertNil(BlinkShareQueue.loadBatch(batchId: batchId, baseURL: tempRoot))
        XCTAssertNil(BlinkShareQueue.loadLatestPendingBatch(baseURL: tempRoot))
        XCTAssertTrue(FileManager.default.fileExists(atPath: stagedFile.path))
    }

    func testSanitizeFileNameAndHexRoundTrip() {
        XCTAssertEqual(BlinkShareQueue.sanitizeFileName("../../secret:photo.jpg"), "secret_photo.jpg")
        XCTAssertEqual(BlinkShareQueue.sanitizeFileName("win*bad?name<1>.txt"), "win_bad_name_1_.txt")
        XCTAssertTrue(BlinkShareQueue.sanitizeFileName("..", fallbackExtension: "png").hasSuffix(".png"))

        let raw = Data([0x01, 0xAB, 0xFF, 0x00])
        let hex = raw.blinkHexString
        XCTAssertEqual(hex, "01abff00")
        XCTAssertEqual(Data(blinkHexString: hex), raw)
        XCTAssertNil(Data(blinkHexString: "zz"))
    }
}
