// The release key. This Mac's Secure Enclave made it, keeps it, and asks for the owner at every
// signature: no program ever has it, this one neither. The file holds what the enclave gives out
// instead, which is of no use on another Mac.
//
//   make FILE      a new key
//   public FILE    its public half
//   sign FILE      the channel on stdin, its signature on stdout

import CryptoKit
import Foundation
import LocalAuthentication

struct Kept: Codable {
    let publicKey: String
    let enclave: Data
}

struct Failure: Error {
    let words: String
    init(_ words: String) { self.words = words }
}

let purpose = Data("instagib update channel 1\n".utf8)
let most = 64 * 1024

func hex(_ bytes: some Sequence<UInt8>) -> String {
    bytes.map { String(format: "%02x", $0) }.joined()
}

/// Nobody uses the key without the owner's finger or password, each time anew.
func asksForTheOwner() throws -> SecAccessControl {
    #if TRIAL
    let trial = ProcessInfo.processInfo.environment["AIM_TRIAL_ALONE"] != nil
    #else
    let trial = false
    #endif
    let flags: SecAccessControlCreateFlags = trial ? [.privateKeyUsage] : [.privateKeyUsage, .userPresence]
    var error: Unmanaged<CFError>?
    let access = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly, flags, &error)
    guard let access else { throw error!.takeRetainedValue() }
    return access
}

/// The kind and the point, as `KEYS` in engine/update/src/names.rs wants it.
func name(_ key: P256.Signing.PublicKey) -> String {
    "p256:" + hex(key.x963Representation)
}

func signature(_ kept: Kept, over bytes: Data, _ question: String) throws -> Data {
    let context = LAContext()
    context.localizedReason = question
    #if TRIAL
    context.interactionNotAllowed = true
    #endif
    let key = try SecureEnclave.P256.Signing.PrivateKey(
        dataRepresentation: kept.enclave, authenticationContext: context)
    guard name(key.publicKey) == kept.publicKey else { throw Failure("the file is damaged") }
    let signature = try key.signature(for: bytes)
    guard key.publicKey.isValidSignature(signature, for: bytes) else { throw Failure("the signature is none") }
    return signature.rawRepresentation
}

func make() throws -> Kept {
    guard SecureEnclave.isAvailable else { throw Failure("this Mac has no Secure Enclave") }
    let key = try SecureEnclave.P256.Signing.PrivateKey(accessControl: asksForTheOwner())
    let kept = Kept(publicKey: name(key.publicKey), enclave: key.dataRepresentation)
    #if TRIAL
    // For the test that such a key signs nothing without the owner.
    if ProcessInfo.processInfo.environment["AIM_TRIAL_UNUSED"] != nil { return kept }
    #endif
    // Before any app is told to trust it. This is no channel, so no app would take it.
    _ = try signature(kept, over: Data("instagib release key\n".utf8), "use the new release key once, to see that it works")
    return kept
}

/// A new file for the owner alone. One that is there stays: a key that is lost is gone.
func keep(_ kept: Kept, _ path: String) throws {
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
    let bytes = try encoder.encode(kept)
    let file = open(path, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, 0o600)
    guard file >= 0 else { throw Failure("\(path): \(String(cString: strerror(errno)))") }
    let handle = FileHandle(fileDescriptor: file, closeOnDealloc: true)
    try handle.write(contentsOf: bytes)
    try handle.synchronize()
}

func read(_ path: String) throws -> Kept {
    let bytes = try Data(contentsOf: URL(fileURLWithPath: path))
    guard let kept = try? JSONDecoder().decode(Kept.self, from: bytes) else {
        throw Failure("\(path) holds no key of the enclave")
    }
    return kept
}

/// What the owner says yes to, taken from the bytes themselves and not from whoever sent them.
func question(_ bytes: Data) throws -> String {
    struct Channel: Decodable {
        let version: String
        let serial: UInt64
        let share: Int
        let paused: Bool
        let least: String?
    }
    let isVersion = { (text: String) in
        text.count <= 20 && text.allSatisfy { $0.isASCII && ($0.isNumber || $0 == ".") }
    }
    guard bytes.starts(with: purpose),
        let channel = try? JSONDecoder().decode(Channel.self, from: bytes.dropFirst(purpose.count)),
        isVersion(channel.version), isVersion(channel.least ?? "")
    else { throw Failure("this is no channel of ours, and nothing else is signed") }
    return "sign Instagib Arena \(channel.version), \(reach(channel)), serial \(channel.serial)"

    // As `record::reach` has it: who gets it without asking.
    func reach(_ channel: Channel) -> String {
        let least = channel.least ?? ""
        if channel.paused { return "for nobody, paused" }
        if channel.share == 100 || least == channel.version { return "for everybody" }
        if least.isEmpty { return "for \(channel.share) of 100 players" }
        return "for everybody before \(least) and \(channel.share) of 100 others"
    }
}

func run(_ words: [String]) throws -> String {
    switch (words.first, words.count) {
    case ("make", 2):
        let kept = try make()
        try keep(kept, words[1])
        return kept.publicKey
    case ("public", 2):
        return try read(words[1]).publicKey
    case ("sign", 2):
        let bytes = try FileHandle.standardInput.read(upToCount: most + 1) ?? Data()
        guard bytes.count <= most else { throw Failure("that is too long") }
        let what = try question(bytes)
        return hex(try signature(read(words[1]), over: bytes, what))
    #if TRIAL
    case ("ask", 1):
        return try question(FileHandle.standardInput.read(upToCount: most) ?? Data())
    #endif
    default:
        throw Failure("make FILE | public FILE | sign FILE")
    }
}

do {
    print(try run(Array(CommandLine.arguments.dropFirst())))
} catch let failure as Failure {
    FileHandle.standardError.write(Data((failure.words + "\n").utf8))
    exit(1)
} catch {
    FileHandle.standardError.write(Data("\(error.localizedDescription) (\((error as NSError).domain) \((error as NSError).code))\n".utf8))
    exit(1)
}
