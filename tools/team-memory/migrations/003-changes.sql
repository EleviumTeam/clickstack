-- Historical verified-candidate audit data, never accepted/current root authority.
ALTER TABLE clickstack_memory.schema_versions DROP CONSTRAINT schema_versions_version_check;
ALTER TABLE clickstack_memory.schema_versions ADD CONSTRAINT schema_versions_version_check CHECK(version IN (1,2,3));
CREATE TABLE clickstack_memory.verified_changes (
 project_id text COLLATE "C" NOT NULL,
 mutation_id text COLLATE "C" NOT NULL CHECK(mutation_id ~ '^[a-f0-9]{64}$'),
 receipt_id text NOT NULL CHECK(receipt_id ~ '^[a-f0-9]{64}$'),
 base_project_root text COLLATE "C" NOT NULL CHECK(base_project_root ~ '^[a-f0-9]{64}$'),
 candidate_project_root text COLLATE "C" NOT NULL CHECK(candidate_project_root ~ '^[a-f0-9]{64}$'),
 knowledge_revision text NOT NULL CHECK(knowledge_revision ~ '^[a-f0-9]{64}$'),
 payload_sha256 text NOT NULL CHECK(payload_sha256 ~ '^[a-f0-9]{64}$'),
 canonical_payload bytea NOT NULL CHECK(octet_length(canonical_payload) BETWEEN 1 AND 294912),
 PRIMARY KEY(project_id,mutation_id),
 FOREIGN KEY(project_id,base_project_root) REFERENCES clickstack_memory.revisions(project_id,project_root),
 FOREIGN KEY(project_id,candidate_project_root) REFERENCES clickstack_memory.revisions(project_id,project_root),
 CHECK(encode(sha256(canonical_payload),'hex')=payload_sha256)
);
ALTER TABLE clickstack_memory.verified_changes ENABLE ROW LEVEL SECURITY;
ALTER TABLE clickstack_memory.verified_changes FORCE ROW LEVEL SECURITY;
CREATE POLICY change_read ON clickstack_memory.verified_changes FOR SELECT
 USING(clickstack_memory.project_access(project_id,false));
CREATE POLICY change_write ON clickstack_memory.verified_changes FOR INSERT
 WITH CHECK(clickstack_memory.project_access(project_id,true));
REVOKE ALL ON clickstack_memory.verified_changes FROM PUBLIC;
GRANT SELECT,INSERT ON clickstack_memory.verified_changes TO clickstack_memory_client;
