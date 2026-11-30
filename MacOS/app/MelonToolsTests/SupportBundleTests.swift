import XCTest
@testable import MelonTools

@MainActor
final class SupportBundleTests: XCTestCase {
    func testRedactsCommonSecretShapes() {
        let text = """
        Authorization: Bearer abc.def.ghi
        api_key: sk-or-v1-1234567890
        management-secret: melon-secret-value
        password = hunter2
        """
        let redacted = SupportBundleService.redact(text)
        XCTAssertFalse(redacted.contains("abc.def.ghi"))
        XCTAssertFalse(redacted.contains("sk-or-v1-1234567890"))
        XCTAssertFalse(redacted.contains("melon-secret-value"))
        XCTAssertFalse(redacted.contains("hunter2"))
        XCTAssertTrue(redacted.contains("[redacted]"))
    }

    func testRedactsQuotedYamlAndJsonKeys() {
        let text = """
        - api-key: "nvapi-1234567890abcdef"
        - api-key: 'gsk_1234567890abcdef'
        {"apiKey": "AIzaSyD-1234567890abcdefghij", "managementSecret": "melon-abcdefgh"}
        password: "hunter2"
        """
        let redacted = SupportBundleService.redact(text)
        XCTAssertFalse(redacted.contains("nvapi-1234567890abcdef"))
        XCTAssertFalse(redacted.contains("gsk_1234567890abcdef"))
        XCTAssertFalse(redacted.contains("AIzaSyD-1234567890abcdefghij"))
        XCTAssertFalse(redacted.contains("melon-abcdefgh"))
        XCTAssertFalse(redacted.contains("hunter2"))
        XCTAssertTrue(redacted.contains("[redacted]"))
    }

    func testRedactsStandaloneProviderKeys() {
        let text = "keys: nvapi-abcdefgh12345678 gsk_abcdefgh12345678 xai-abcdefgh12345678 hf_abcdefgh12345678"
        let redacted = SupportBundleService.redact(text)
        for key in ["nvapi-abcdefgh12345678", "gsk_abcdefgh12345678", "xai-abcdefgh12345678", "hf_abcdefgh12345678"] {
            XCTAssertFalse(redacted.contains(key), key)
        }
    }
}
