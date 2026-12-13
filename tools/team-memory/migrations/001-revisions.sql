-- Dedicated ClickStack database only. The runner owns transaction/checksum/retry.
DO $$ BEGIN
 IF EXISTS (SELECT 1 FROM pg_catalog.pg_roles WHERE rolname='clickstack_memory_client'
            AND (rolcanlogin OR rolsuper OR rolbypassrls OR rolcreaterole OR rolcreatedb OR rolreplication))
 THEN RAISE EXCEPTION 'incompatible memory client role'; END IF;
 IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_roles WHERE rolname='clickstack_memory_client')
 THEN CREATE ROLE clickstack_memory_client NOLOGIN NOSUPERUSER NOBYPASSRLS NOCREATEROLE NOCREATEDB NOREPLICATION; END IF;
END $$;
DO $$ BEGIN
 IF EXISTS(SELECT 1 FROM pg_catalog.pg_roles r WHERE pg_catalog.pg_has_role('clickstack_memory_client',r.oid,'MEMBER') AND
 (r.rolsuper OR r.rolbypassrls OR r.rolcreaterole OR r.rolcreatedb OR r.rolreplication OR left(r.rolname::text,3)='pg_' OR r.oid=CURRENT_USER::regrole OR r.oid=(SELECT datdba FROM pg_catalog.pg_database WHERE datname=current_database())))
 THEN RAISE EXCEPTION 'privileged memory client role membership'; END IF;
END $$;
CREATE EXTENSION IF NOT EXISTS vector WITH SCHEMA public;
CREATE SCHEMA clickstack_memory;
REVOKE ALL ON SCHEMA clickstack_memory FROM PUBLIC;
GRANT USAGE ON SCHEMA clickstack_memory TO clickstack_memory_client;
CREATE TABLE clickstack_memory.schema_versions (
 version integer PRIMARY KEY CHECK(version=1),
 checksum text NOT NULL CHECK(checksum ~ '^[a-f0-9]{64}$')
);
CREATE TABLE clickstack_memory.project_memberships (
 principal name NOT NULL,
 project_id text COLLATE "C" NOT NULL CHECK(project_id ~ '^[A-Za-z0-9._-]{1,96}$'),
 can_write boolean NOT NULL,
 PRIMARY KEY(principal,project_id)
);
CREATE FUNCTION clickstack_memory.project_access(requested_project text,write_requested boolean)
RETURNS boolean LANGUAGE sql STABLE SECURITY DEFINER SET search_path=pg_catalog AS $$
 SELECT EXISTS(SELECT 1 FROM clickstack_memory.project_memberships m
 WHERE m.principal=SESSION_USER AND m.project_id=requested_project AND (NOT write_requested OR m.can_write))
$$;
REVOKE ALL ON FUNCTION clickstack_memory.project_access(text,boolean) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION clickstack_memory.project_access(text,boolean) TO clickstack_memory_client;
CREATE TABLE clickstack_memory.revisions (
 project_id text COLLATE "C" NOT NULL CHECK(project_id ~ '^[A-Za-z0-9._-]{1,96}$'),
 project_root text COLLATE "C" NOT NULL CHECK(project_root ~ '^[a-f0-9]{64}$'),
 canonical_source bytea NOT NULL CHECK(octet_length(canonical_source) BETWEEN 1 AND 4194304),
 knowledge_revision text COLLATE "C" NOT NULL CHECK(knowledge_revision ~ '^[a-f0-9]{64}$'),
 canonical_knowledge bytea NOT NULL CHECK(octet_length(canonical_knowledge) BETWEEN 1 AND 1048576),
 native_summary jsonb NOT NULL,
 PRIMARY KEY(project_id,project_root),
 CHECK(encode(sha256(canonical_source),'hex')=project_root),
 CHECK(encode(sha256(canonical_knowledge),'hex')=knowledge_revision),
 CHECK(jsonb_typeof(native_summary)='object'),
 CHECK(native_summary ?& ARRAY['domain','schema_version','project_id','project_root','module_root','module_source_root','knowledge_revision','authority','release_authorized']),
 CHECK(native_summary - ARRAY['domain','schema_version','project_id','project_root','module_root','module_source_root','knowledge_revision','authority','release_authorized']='{}'::jsonb),
 CHECK((native_summary->>'domain'='clickstack.project-source-summary' AND native_summary->'schema_version'='1'::jsonb) IS TRUE),
 CHECK((native_summary->>'authority'='DATA_SNAPSHOT_ONLY' AND native_summary->'release_authorized'='false'::jsonb) IS TRUE),
 CHECK((native_summary->>'project_id'=project_id AND native_summary->>'project_root'=project_root AND native_summary->>'knowledge_revision'=knowledge_revision) IS TRUE),
 CHECK((native_summary->>'module_root' ~ '^[a-f0-9]{64}$' AND native_summary->>'module_source_root' ~ '^[a-f0-9]{64}$') IS TRUE)
);
CREATE TABLE clickstack_memory.knowledge_records (
 project_id text COLLATE "C" NOT NULL,
 project_root text COLLATE "C" NOT NULL,
 kind text COLLATE "C" NOT NULL CHECK(kind IN ('rule','decision')),
 record_id text COLLATE "C" NOT NULL CHECK(record_id ~ '^[A-Za-z0-9._-]{1,96}$'),
 status text NOT NULL CHECK(status IN ('proposed','accepted','rejected','superseded','revoked')),
 canonical_record bytea NOT NULL CHECK(octet_length(canonical_record) BETWEEN 1 AND 1048576),
 content_sha256 text NOT NULL CHECK(content_sha256 ~ '^[a-f0-9]{64}$'),
 PRIMARY KEY(project_id,project_root,kind,record_id),
 FOREIGN KEY(project_id,project_root) REFERENCES clickstack_memory.revisions(project_id,project_root),
 CHECK(encode(sha256(canonical_record),'hex')=content_sha256)
);
ALTER TABLE clickstack_memory.revisions ENABLE ROW LEVEL SECURITY;
ALTER TABLE clickstack_memory.revisions FORCE ROW LEVEL SECURITY;
CREATE POLICY revision_read ON clickstack_memory.revisions FOR SELECT
 USING(clickstack_memory.project_access(project_id,false));
CREATE POLICY revision_write ON clickstack_memory.revisions FOR INSERT
 WITH CHECK(clickstack_memory.project_access(project_id,true));
ALTER TABLE clickstack_memory.knowledge_records ENABLE ROW LEVEL SECURITY;
ALTER TABLE clickstack_memory.knowledge_records FORCE ROW LEVEL SECURITY;
CREATE POLICY knowledge_read ON clickstack_memory.knowledge_records FOR SELECT
 USING(clickstack_memory.project_access(project_id,false));
CREATE POLICY knowledge_write ON clickstack_memory.knowledge_records FOR INSERT
 WITH CHECK(clickstack_memory.project_access(project_id,true));
REVOKE ALL ON ALL TABLES IN SCHEMA clickstack_memory FROM PUBLIC;
GRANT SELECT ON clickstack_memory.schema_versions TO clickstack_memory_client;
GRANT SELECT,INSERT ON clickstack_memory.revisions,clickstack_memory.knowledge_records TO clickstack_memory_client;
