import Foundation
import os

/// One removed account that is kept for a while, so a mistaken removal can be
/// undone without signing in again.
///
/// The entry carries the same secret material the live pools hold: Codex
/// tokens for a Codex account, the engine auth file for an Antigravity
/// account. It lives in `trash.json` with mode 0600 next to the vault, is
/// dropped after `AccountTrashStore.retentionDays`, and is the only place a
/// removed account still exists after the source file is gone.
struct TrashedAccount: Codable, Identifiable, Equatable {
    enum Platform: String, Codable {
        case codex
        case antigravity

        var title: String {
            switch self {
            case .codex: return "Codex"
            case .antigravity: return "Antigravity"
            }
        }
    }

    /// The engine auth file exactly as it was on disk. Restoring writes these
    /// bytes back, so a pool member returns with its project, proxy and
    /// disabled state intact.
    struct AntigravityPayload: Codable, Equatable {
        var fileName: String
        var contents: String
        var email: String?
        var projectID: String?
    }

    var id: String = UUID().uuidString
    var platform: Platform
    var displayName: String
    var deletedAt: Date
    var expiresAt: Date
    var codex: CodexAccount?
    var antigravity: AntigravityPayload?
}

/// Recycle bin for Codex and Antigravity accounts.
///
/// Contract:
/// - file `~/Library/Application Support/MelonTools/trash.json`, 0600, atomic;
/// - retention 30 days, at most 50 entries (oldest dropped first);
/// - a corrupt or newer file is never overwritten: the store goes read-only
///   and reports it, because the file holds credentials;
/// - removing an account from the bin is the only operation that deletes the
///   stored secret for good.
@MainActor
final class AccountTrashStore: ObservableObject {
    static let shared = AccountTrashStore()

    static let retentionDays = 30
    static let maximumEntries = 50

    private static let logger = Logger(subsystem: "dev.melontools.app", category: "AccountTrash")

    /// On-disk shape. A schema version lets a future build refuse to
    /// downgrade-write over entries it does not understand.
    struct File: Codable, Equatable {
        var schemaVersion = 1
        var entries: [TrashedAccount] = []
    }

    @Published private(set) var entries: [TrashedAccount] = []
    @Published private(set) var lastError: String?
    @Published private(set) var isLoaded = false

    private let directory: URL
    private var readOnly = false

    init(directory: URL = CodexStore.supportDir) {
        self.directory = directory
    }

    var fileURL: URL { directory.appendingPathComponent("trash.json") }

    var count: Int { entries.count }

    // MARK: - Load / save

    func load(now: Date = Date()) {
        readOnly = false
        lastError = nil
        guard FileManager.default.fileExists(atPath: fileURL.path) else {
            entries = []
            isLoaded = true
            return
        }
        do {
            let data = try Data(contentsOf: fileURL)
            if let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
               let version = object["schemaVersion"] as? Int,
               version > File().schemaVersion {
                readOnly = true
                isLoaded = true
                lastError = L("The trash file was written by a newer Melon Tools. Update the app before changing it.")
                return
            }
            let file = try JSONDecoder().decode(File.self, from: data)
            entries = file.entries
            isLoaded = true
            if prune(now: now) { save() }
        } catch {
            // Never replace an unreadable bin with an empty one: it still
            // holds account credentials the user may want back.
            readOnly = true
            entries = []
            isLoaded = true
            lastError = L("The trash file could not be read. It was left on disk unchanged.")
            Self.logger.error("trash decode failed: \(error.localizedDescription, privacy: .public)")
        }
    }

    private func save() {
        guard !readOnly else { return }
        do {
            let data = try JSONEncoder.pretty.encode(File(entries: entries))
            try SecureFile.write(data, to: fileURL)
        } catch {
            lastError = L("Could not save the trash file.")
            Self.logger.error("trash save failed: \(error.localizedDescription, privacy: .public)")
        }
    }

    // MARK: - Add

    @discardableResult
    func add(codex account: CodexAccount, now: Date = Date()) -> Bool {
        guard !readOnly else {
            lastError = L("The trash file is read-only, so the account was not kept for restore.")
            return false
        }
        // A repeated removal of the same account replaces the older copy
        // instead of stacking duplicates that expire at different times.
        entries.removeAll { $0.codex?.id == account.id }
        entries.insert(
            TrashedAccount(
                platform: .codex,
                displayName: account.displayName,
                deletedAt: now,
                expiresAt: now.addingTimeInterval(TimeInterval(Self.retentionDays) * 86_400),
                codex: account
            ),
            at: 0
        )
        prune(now: now)
        save()
        return true
    }

    @discardableResult
    func add(antigravity file: AntigravityAuthService.AuthFile, contents: Data, now: Date = Date()) -> Bool {
        guard !readOnly else {
            lastError = L("The trash file is read-only, so the account was not kept for restore.")
            return false
        }
        guard let text = String(data: contents, encoding: .utf8) else {
            lastError = L("The account file is not valid UTF-8, so it was not kept for restore.")
            return false
        }
        entries.removeAll { $0.antigravity?.fileName == file.name }
        entries.insert(
            TrashedAccount(
                platform: .antigravity,
                displayName: file.email ?? file.name,
                deletedAt: now,
                expiresAt: now.addingTimeInterval(TimeInterval(Self.retentionDays) * 86_400),
                antigravity: TrashedAccount.AntigravityPayload(
                    fileName: file.name,
                    contents: text,
                    email: file.email,
                    projectID: file.projectID
                )
            ),
            at: 0
        )
        prune(now: now)
        save()
        return true
    }

    // MARK: - Restore / delete

    /// Puts the account back into its pool. The entry leaves the bin only
    /// when the platform restore succeeded, so a failure keeps the only copy.
    @discardableResult
    func restore(_ entry: TrashedAccount) async -> Bool {
        lastError = nil
        switch entry.platform {
        case .codex:
            guard let account = entry.codex else { return false }
            guard CodexStore.shared.restore(account) else {
                lastError = L("This account is already in the pool.")
                return false
            }
        case .antigravity:
            guard let payload = entry.antigravity else { return false }
            let url = CodexGatewayService.authDir.appendingPathComponent(payload.fileName)
            guard !FileManager.default.fileExists(atPath: url.path) else {
                lastError = L("This account is already in the Antigravity pool.")
                return false
            }
            do {
                try SecureFile.write(Data(payload.contents.utf8), to: url)
            } catch {
                lastError = L("Could not restore the Antigravity account file.")
                Self.logger.error("restore write failed: \(error.localizedDescription, privacy: .public)")
                return false
            }
            await AntigravityPoolStore.shared.refresh(forceQuota: false)
        }
        entries.removeAll { $0.id == entry.id }
        save()
        return true
    }

    func deletePermanently(_ entry: TrashedAccount) {
        entries.removeAll { $0.id == entry.id }
        save()
    }

    func empty() {
        entries.removeAll()
        save()
    }

    /// Export of one entry as JSON. The payload contains credentials, so the
    /// caller must warn before writing it to a user-chosen location.
    func exportData(for entry: TrashedAccount) -> Data? {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        encoder.dateEncodingStrategy = .iso8601
        return try? encoder.encode(entry)
    }

    // MARK: - Retention

    /// Drops expired entries and enforces the size cap. Returns true when the
    /// list changed and needs to be written.
    @discardableResult
    private func prune(now: Date) -> Bool {
        let before = entries
        entries.removeAll { $0.expiresAt <= now }
        if entries.count > Self.maximumEntries {
            entries = Array(
                entries
                    .sorted { $0.deletedAt > $1.deletedAt }
                    .prefix(Self.maximumEntries)
            )
        }
        return entries != before
    }
}
