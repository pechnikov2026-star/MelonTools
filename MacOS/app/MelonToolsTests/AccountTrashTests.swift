import XCTest
@testable import MelonTools

@MainActor
final class AccountTrashTests: XCTestCase {
    private var directory: URL!

    override func setUp() async throws {
        directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("melon-trash-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    }

    override func tearDown() async throws {
        try? FileManager.default.removeItem(at: directory)
    }

    private func account(email: String, id: String = UUID().uuidString) -> CodexAccount {
        var account = CodexAccount(tokens: CodexTokens(access_token: "at-test", refresh_token: "rt-test"))
        account.id = id
        account.email = email
        return account
    }

    // MARK: - Storage

    func testCodexEntryRoundTripsAndStaysPrivate() throws {
        let store = AccountTrashStore(directory: directory)
        let account = account(email: "user@example.com")
        XCTAssertTrue(store.add(codex: account))

        let reloaded = AccountTrashStore(directory: directory)
        reloaded.load()
        XCTAssertEqual(reloaded.entries.count, 1)
        XCTAssertEqual(reloaded.entries.first?.platform, .codex)
        XCTAssertEqual(reloaded.entries.first?.displayName, "user@example.com")
        XCTAssertEqual(reloaded.entries.first?.codex?.tokens.refresh_token, "rt-test")

        let attributes = try FileManager.default.attributesOfItem(atPath: reloaded.fileURL.path)
        XCTAssertEqual((attributes[.posixPermissions] as? NSNumber)?.intValue, 0o600)
    }

    func testAntigravityEntryKeepsTheEngineFileAndReplacesDuplicates() {
        let store = AccountTrashStore(directory: directory)
        let file = AntigravityAuthService.AuthFile(
            name: "antigravity-a@example.com.json",
            path: "/tmp/antigravity-a@example.com.json",
            email: "a@example.com",
            accessToken: "ya29",
            projectID: "project-1",
            type: "antigravity",
            proxyURL: nil
        )
        XCTAssertTrue(store.add(antigravity: file, contents: Data("{\"a\":1}".utf8)))
        XCTAssertTrue(store.add(antigravity: file, contents: Data("{\"a\":2}".utf8)))

        XCTAssertEqual(store.entries.count, 1)
        XCTAssertEqual(store.entries.first?.antigravity?.contents, "{\"a\":2}")
        XCTAssertEqual(store.entries.first?.antigravity?.projectID, "project-1")
    }

    func testMissingFileLoadsEmpty() {
        let store = AccountTrashStore(directory: directory)
        store.load()
        XCTAssertTrue(store.entries.isEmpty)
        XCTAssertNil(store.lastError)
        XCTAssertTrue(store.isLoaded)
    }

    // MARK: - Retention

    func testExpiredEntriesAreDroppedOnLoad() {
        let store = AccountTrashStore(directory: directory)
        let old = Date().addingTimeInterval(-TimeInterval(AccountTrashStore.retentionDays + 1) * 86_400)
        XCTAssertTrue(store.add(codex: account(email: "old@example.com"), now: old))
        XCTAssertEqual(store.entries.count, 1)

        let reloaded = AccountTrashStore(directory: directory)
        reloaded.load()
        XCTAssertTrue(reloaded.entries.isEmpty)
    }

    func testEntryStoresTheRetentionDeadline() {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let store = AccountTrashStore(directory: directory)
        store.add(codex: account(email: "user@example.com"), now: now)
        let expected = now.addingTimeInterval(TimeInterval(AccountTrashStore.retentionDays) * 86_400)
        XCTAssertEqual(store.entries.first?.expiresAt, expected)
    }

    func testSizeCapDropsTheOldestEntries() {
        let store = AccountTrashStore(directory: directory)
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        for index in 0..<(AccountTrashStore.maximumEntries + 5) {
            store.add(
                codex: account(email: "user\(index)@example.com"),
                now: now.addingTimeInterval(TimeInterval(index))
            )
        }
        XCTAssertEqual(store.entries.count, AccountTrashStore.maximumEntries)
        XCTAssertEqual(store.entries.first?.displayName, "user\(AccountTrashStore.maximumEntries + 4)@example.com")
    }

    // MARK: - Write protection

    func testUnreadableFileIsNeverOverwritten() throws {
        let path = directory.appendingPathComponent("trash.json")
        let garbage = Data("not json".utf8)
        try garbage.write(to: path)

        let store = AccountTrashStore(directory: directory)
        store.load()
        XCTAssertNotNil(store.lastError)
        XCTAssertFalse(store.add(codex: account(email: "user@example.com")))

        XCTAssertEqual(try Data(contentsOf: path), garbage)
    }

    // MARK: - Export

    func testExportContainsTheEntryAndCredentials() throws {
        let store = AccountTrashStore(directory: directory)
        let account = account(email: "user@example.com")
        store.add(codex: account)

        let data = try XCTUnwrap(store.exportData(for: try XCTUnwrap(store.entries.first)))
        let object = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        XCTAssertEqual(object["platform"] as? String, "codex")
        XCTAssertEqual(object["displayName"] as? String, "user@example.com")
        XCTAssertNotNil(object["codex"])
    }

    // MARK: - Pool leader notice

    private func blockedAccount(email: String) -> CodexAccount {
        var account = account(email: email)
        account.quotaBlock = CodexQuotaBlock(
            cause: .hourlyExhausted,
            remainingPercent: 0,
            thresholdPercent: nil,
            resetAt: nil,
            blockedAt: Date(),
            source: "gateway"
        )
        return account
    }

    func testNoticeFiresWhenTheBlockedLeaderIsReplaced() {
        let leader = blockedAccount(email: "leader@example.com")
        var next = account(email: "next@example.com")
        var quota = CodexQuota()
        quota.hourlyRemainingPercent = 80
        quota.weeklyRemainingPercent = 60
        next.quota = quota
        let accounts = [leader, next]
        let resolution = CodexRoutingPlanner.resolve(accounts: accounts, strategy: .auto, manualOrder: [])

        let change = CodexStore.leaderChangeNotice(
            previousLeader: leader.id,
            resolution: resolution,
            accounts: accounts
        )
        XCTAssertEqual(change?.from.id, leader.id)
        XCTAssertEqual(change?.to.id, next.id)
        let body = CodexStore.leaderChangeBody(from: change!.from, to: change!.to)
        XCTAssertTrue(body.hasPrefix("leader@example.com → next@example.com"))
        XCTAssertTrue(body.contains("80%"))
        XCTAssertTrue(body.contains("60%"))
    }

    func testNoticeStaysSilentWithoutAForcedHandOver() {
        let leader = account(email: "leader@example.com")
        let other = account(email: "other@example.com")
        let accounts = [leader, other]
        let resolution = CodexRoutingPlanner.resolve(accounts: accounts, strategy: .auto, manualOrder: [])

        XCTAssertNil(CodexStore.leaderChangeNotice(
            previousLeader: leader.id,
            resolution: resolution,
            accounts: accounts
        ))
        XCTAssertNil(CodexStore.leaderChangeNotice(
            previousLeader: nil,
            resolution: resolution,
            accounts: accounts
        ))
    }

    func testNoticeIgnoresARemovedLeader() {
        let leader = blockedAccount(email: "leader@example.com")
        let next = account(email: "next@example.com")
        let resolution = CodexRoutingPlanner.resolve(accounts: [next], strategy: .auto, manualOrder: [])

        XCTAssertNil(CodexStore.leaderChangeNotice(
            previousLeader: leader.id,
            resolution: resolution,
            accounts: [next]
        ))
    }
}
