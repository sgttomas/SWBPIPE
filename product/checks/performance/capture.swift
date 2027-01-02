// Sample the window server independently of the redraw clock.
// Window pixels stay in memory until the driver supplies the canvas and interval.
import Foundation
import ImageIO
import ScreenCaptureKit
import AppKit

struct Failure: Error, CustomStringConvertible {
    let description: String
    init(_ message: String) { description = message }
}

struct Turn: Decodable {
    let left, top, width, height, innerWidth, innerHeight, startMs, endMs: Double

    func crop(window: CGSize, pixels: CGSize) throws -> CGRect {
        // The unzoomed Tauri webview fills the window below its title bar.
        let bar = window.height - innerHeight
        guard abs(window.width - innerWidth) <= 1, (0...100).contains(bar),
              left >= 0, top >= 0, width > 0, height > 0,
              left + width <= innerWidth, top + height <= innerHeight else {
            throw Failure("Canvas outside the app window")
        }
        let sx = pixels.width / window.width, sy = pixels.height / window.height
        return CGRect(x: left * sx, y: (bar + top) * sy, width: width * sx, height: height * sy).integral
    }
}

struct Sample: Encodable {
    let displayMs: Double
    let path: String
    let tiles: Int
    let angleDeg: Double?
}

struct Frame {
    let displayMs: Double
    let width, height, stride: Int
    let bytes: NSData

    func sample(in crop: CGRect, to url: URL) throws -> Sample {
        let data = try bytes.decompressed(using: .lz4)
        guard CGRect(x: 0, y: 0, width: width, height: height).contains(crop),
              let provider = CGDataProvider(data: data as CFData),
              let window = CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: stride, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                bitmapInfo: [.byteOrder32Little, CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue)],
                provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent),
              let image = window.cropping(to: crop),
              let out = CGImageDestinationCreateWithURL(url as CFURL, "public.png" as CFString, 1, nil)
        else { throw Failure("Cannot crop the window image") }
        CGImageDestinationAddImage(out, image, nil)
        guard CGImageDestinationFinalize(out) else { throw Failure("Cannot save the canvas") }

        // Both result palettes are teal. Keep partially covered pixels on the
        // thin header, excluding neutral grid/text and the RGB axis colours.
        // Give a dense patch (e.g. a moving indicator) only one vote per tile.
        let bgra = data.bytes.assumingMemoryBound(to: UInt8.self)
        let tile = max(1, min(image.width, image.height) / 64)
        var points = [CGPoint]()
        for y in Swift.stride(from: 0, to: image.height, by: tile) {
            for x in Swift.stride(from: 0, to: image.width, by: tile) {
                search: for row in y..<min(y + tile, image.height) {
                    var p = bgra + (Int(crop.minY) + row) * stride + 4 * (Int(crop.minX) + x)
                    for _ in x..<min(x + tile, image.width) {
                        let b = Int(p[0]), g = Int(p[1]), r = Int(p[2])
                        if min(b, g) - r >= 9 && 2 * abs(g - b) < g - r {
                            points.append(CGPoint(x: x / tile, y: y / tile))
                            break search
                        }
                        p += 4
                    }
                }
            }
        }
        return Sample(displayMs: displayMs, path: url.path, tiles: points.count, angleDeg: axis(points))
    }
}

// This rack has one long header with short branches and loops. Its projected
// principal axis is unchanged by translation. Refuse a short or diffuse cloud
// rather than attributing the direction of an animation to the rack.
func axis(_ points: [CGPoint]) -> Double? {
    guard points.count >= 10 else { return nil }
    let n = Double(points.count)
    let x = points.reduce(0) { $0 + $1.x } / n
    let y = points.reduce(0) { $0 + $1.y } / n
    var xx = 0.0, yy = 0.0, xy = 0.0
    for p in points {
        xx += (p.x - x) * (p.x - x)
        yy += (p.y - y) * (p.y - y)
        xy += (p.x - x) * (p.y - y)
    }
    let gap = hypot(xx - yy, 2 * xy)
    guard gap >= 0.90 * (xx + yy), gap >= n * 16 else { return nil }
    return atan2(2 * xy, xx - yy) * 90 / .pi
}

func samples(_ frames: [Frame], _ turn: Turn, window: CGSize, directory: URL) throws -> [Sample] {
    guard turn.startMs < turn.endMs else { throw Failure("Invalid turn timestamps") }
    var result = [Sample]()
    for frame in frames where (turn.startMs...turn.endMs).contains(frame.displayMs) {
        try autoreleasepool {
            let crop = try turn.crop(window: window, pixels: CGSize(width: frame.width, height: frame.height))
            let url = directory.appendingPathComponent("view-\(result.count).png")
            result.append(try frame.sample(in: crop, to: url))
        }
    }
    return result
}

@available(macOS 14, *)
final class Recorder: NSObject, SCStreamOutput, SCStreamDelegate {
    let queue = DispatchQueue(label: "window samples")
    private var frames = [Frame]()
    private var retained = 0
    private let epochMs = Date().timeIntervalSince1970 * 1000 -
        CMClockGetTime(CMClockGetHostTimeClock()).seconds * 1000

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        fail(error)
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer buffer: CMSampleBuffer, of type: SCStreamOutputType) {
        guard let info = (CMSampleBufferGetSampleAttachmentsArray(buffer, createIfNecessary: false)
                          as? [[SCStreamFrameInfo: Any]])?.first,
              info[.status] as? Int == SCFrameStatus.complete.rawValue,
              let time = info[.displayTime] as? UInt64, let image = buffer.imageBuffer else { return }
        let displayMs = epochMs + CMClockMakeHostTimeFromSystemUnits(time).seconds * 1000
        guard CVPixelBufferGetPixelFormatType(image) == kCVPixelFormatType_32BGRA,
              CVPixelBufferLockBaseAddress(image, .readOnly) == kCVReturnSuccess else {
            fail(Failure("Cannot lock the window image"))
        }
        defer { CVPixelBufferUnlockBaseAddress(image, .readOnly) }
        let stride = CVPixelBufferGetBytesPerRow(image), height = CVPixelBufferGetHeight(image)
        do {
            guard let address = CVPixelBufferGetBaseAddress(image) else { throw Failure("Empty window image") }
            let data = NSData(bytesNoCopy: address, length: stride * height, freeWhenDone: false)
            let compressed = try data.compressed(using: .lz4)
            retained += compressed.length
            guard retained <= 256 * 1024 * 1024 else { throw Failure("Window capture exceeded 256 MiB") }
            frames.append(Frame(displayMs: displayMs, width: CVPixelBufferGetWidth(image),
                                height: height, stride: stride, bytes: compressed))
            if frames.count == 1 { FileHandle.standardOutput.write(Data("ready\n".utf8)) }
        } catch { fail(error) }
    }

    @MainActor
    func run(pid: pid_t, directory: URL) async throws {
        // Why: The command-line observer needs a window-server connection before the capture query.
        _ = NSApplication.shared.setActivationPolicy(.prohibited)
        _ = CGMainDisplayID()
        guard CGPreflightScreenCaptureAccess() else {
            throw Failure("Screen recording access is unavailable. No permission was requested.")
        }
        let content = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
        let windows = content.windows.filter { $0.owningApplication?.processID == pid && $0.windowLayer == 0 }
        guard windows.count == 1, let window = windows.first else {
            throw Failure("Expected exactly one visible normal window for the app PID")
        }
        let filter = SCContentFilter(desktopIndependentWindow: window)
        let config = SCStreamConfiguration()
        let size = window.frame.size
        let scale = CGFloat(filter.pointPixelScale)
        config.width = Int((size.width * scale).rounded())
        config.height = Int((size.height * scale).rounded())
        config.ignoreShadowsSingleWindow = true
        config.showsCursor = false
        config.pixelFormat = kCVPixelFormatType_32BGRA
        config.colorSpaceName = CGColorSpace.sRGB
        config.minimumFrameInterval = CMTime(value: 1, timescale: 8)
        let stream = SCStream(filter: filter, configuration: config, delegate: self)
        try stream.addStreamOutput(self, type: .screen, sampleHandlerQueue: queue)
        try await stream.startCapture()
        let line = await Task.detached { readLine() }.value
        try await stream.stopCapture()
        guard let line, line != "null" else { return }
        let turn = try JSONDecoder().decode(Turn.self, from: Data(line.utf8))
        let result = try samples(queue.sync { frames }, turn, window: size, directory: directory)
        try emit(result)
    }
}

func emit<T: Encodable>(_ value: T) throws {
    FileHandle.standardOutput.write(try JSONEncoder().encode(value))
}

func fail(_ error: Error) -> Never {
    FileHandle.standardError.write(Data("\(error)\n".utf8))
    exit(1)
}

@main
struct Capture {
    static func main() async {
        do {
            let args = CommandLine.arguments
            if args.count == 2 && args[1] == "--preflight" {
                try emit(["screenCaptureAccess": CGPreflightScreenCaptureAccess()])
                return
            }
            guard args.count == 3 else { throw Failure("Expected --preflight or an app PID or --controls and output directory") }
            let directory = URL(fileURLWithPath: args[2], isDirectory: true)
            if args[1] == "--controls" {
                try controls(directory)
            } else if #available(macOS 14, *), let pid = pid_t(args[1]), pid > 0 {
                try await Recorder().run(pid: pid, directory: directory)
            } else {
                throw Failure("Capture requires macOS 14 or later and a positive PID")
            }
        } catch { fail(error) }
    }
}
