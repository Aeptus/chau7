import XCTest
@testable import Chau7Core

final class SemanticTriggerBridgeTests: XCTestCase {

    func testSemanticTriggerTypeCoversEveryEmittableKind() {
        for kind in NotificationSemanticKind.allCases where kind != .unknown {
            XCTAssertNotNil(
                SemanticTriggerType(kind: kind),
                "kind \(kind.rawValue) has no trigger-type mapping"
            )
        }
        XCTAssertNil(SemanticTriggerType(kind: .unknown), "adapters drop unknown kinds; no trigger type")
    }
}
