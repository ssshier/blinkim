// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "BlinkIM",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [
        .library(name: "BlinkIM", targets: ["BlinkIM"])
    ],
    targets: [
        .binaryTarget(
            name: "BlinkFFI",
            path: "../../dist/ios/BlinkFFI.xcframework"
        ),
        .target(
            name: "BlinkIM",
            dependencies: ["BlinkFFI"],
            path: "Sources/BlinkIM",
            resources: [.copy("Resources/Stickers")]
        ),
        .testTarget(
            name: "BlinkIMTests",
            dependencies: ["BlinkIM"],
            path: "Tests/BlinkIMTests"
        )
    ]
)
