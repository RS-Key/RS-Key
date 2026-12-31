// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

import CryptoTokenKit
import Foundation

/// Run with only the test key attached. Selection asks for presence without creating a credential.
enum FidoCCID {
    enum Failure: Error {
        case noManager, expectedOneSlot, noCard, unexpectedATR, malformedReply, badVersion, badInfo
        case status(UInt16), selection(UInt8?)
    }

    private static let select: [UInt8] = [0, 0xA4, 4, 0, 8, 0xA0, 0, 0, 6, 0x47, 0x2F, 0, 1, 0]

    // Use raw transmit so the reader's short-Le fragments remain visible.
    private static func exchange(_ card: TKSmartCard, _ request: [UInt8]) async throws -> Data {
        var command = request
        var body = Data()
        var expected: Int?
        for _ in 0..<32 {
            let frame = try await card.transmit(Data(command))
            guard frame.count >= 2, let low = frame.last else { throw Failure.malformedReply }
            let high = frame[frame.count - 2]
            let le = Int(command[command.count - 1])
            let limit = le == 0 ? 256 : le
            guard frame.count - 2 <= limit, expected == nil || expected == frame.count - 2 else {
                throw Failure.malformedReply
            }
            body.append(frame.dropLast(2))
            let status = (UInt16(high) << 8) | UInt16(low)
            print(String(format: "INS %02X  bytes %d  SW %04X", command[1], frame.count - 2, status))
            if status == 0x9000 { return body }
            guard high == 0x61, frame.count > 2 else { throw Failure.status(status) }
            expected = low == 0 ? 256 : Int(low)
            command = [0, 0xC0, 0, 0, low]
        }
        throw Failure.malformedReply
    }

    private static func getInfo(_ card: TKSmartCard, le: UInt8) async throws -> Data {
        let reply = try await exchange(card, [0x80, 0x10, 0, 0, 1, 4, le])
        guard reply.count > 256, reply.first == 0, reply[1] & 0xE0 == 0xA0 else {
            throw Failure.badInfo
        }
        return reply
    }

    static func run(presence: Bool) async throws -> [Data] {
        guard let manager = TKSmartCardSlotManager.default else { throw Failure.noManager }
        let names = manager.slotNames
        guard names.count == 1, let name = names.first else { throw Failure.expectedOneSlot }
        guard let slot = await manager.getSlot(withName: name), slot.state == .validCard,
              let card = slot.makeSmartCard() else { throw Failure.noCard }
        // This smoke test targets the stock RS-Key and Token2 Pico images.
        guard let atr = slot.atr?.bytes, atr.range(of: Data("RS-Key".utf8)) != nil else {
            throw Failure.unexpectedATR
        }

        try await card.beginSession()
        defer { card.endSession() }
        let version = try await exchange(card, select)
        guard version == Data("U2F_V2".utf8) || version == Data("FIDO_2_0".utf8) else {
            throw Failure.badVersion
        }
        // getInfo refreshes the encrypted fields on every call. Compare decoded stable fields.
        var replies = [try await getInfo(card, le: 0)]
        replies.append(try await getInfo(card, le: 32))
        if presence {
            print("Confirm authenticatorSelection on the test key.")
            let result = try await exchange(card, [0x80, 0x10, 0, 0, 1, 0x0B, 0])
            guard result == Data([0]) else { throw Failure.selection(result.first) }
            replies.append(try await getInfo(card, le: 0))
        }
        guard replies.allSatisfy({ $0.count == replies[0].count }) else { throw Failure.badInfo }
        return replies
    }
}
