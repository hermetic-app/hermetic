-- A committed navigation change advances this counter in the same transaction.
CREATE TABLE navigation_revision (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    revision INTEGER NOT NULL DEFAULT 0
);
INSERT INTO navigation_revision(id, revision) VALUES (1, 0);

CREATE TRIGGER navigation_projects_insert AFTER INSERT ON projects BEGIN
    UPDATE navigation_revision SET revision = revision + 1 WHERE id = 1;
END;
CREATE TRIGGER navigation_sessions_insert AFTER INSERT ON sessions BEGIN
    UPDATE navigation_revision SET revision = revision + 1 WHERE id = 1;
END;
CREATE TRIGGER navigation_runbooks_insert AFTER INSERT ON runbooks BEGIN
    UPDATE navigation_revision SET revision = revision + 1 WHERE id = 1;
END;
CREATE TRIGGER navigation_runbooks_update AFTER UPDATE ON runbooks BEGIN
    UPDATE navigation_revision SET revision = revision + 1 WHERE id = 1;
END;
CREATE TRIGGER navigation_versions_insert AFTER INSERT ON runbook_versions BEGIN
    UPDATE navigation_revision SET revision = revision + 1 WHERE id = 1;
END;
CREATE TRIGGER navigation_reviews_insert AFTER INSERT ON version_reviews BEGIN
    UPDATE navigation_revision SET revision = revision + 1 WHERE id = 1;
END;
CREATE TRIGGER navigation_reviews_update AFTER UPDATE ON version_reviews BEGIN
    UPDATE navigation_revision SET revision = revision + 1 WHERE id = 1;
END;
