-- Append-only optional advisory index. Never a source of code acceptance.
ALTER TABLE clickstack_memory.schema_versions DROP CONSTRAINT schema_versions_version_check;
ALTER TABLE clickstack_memory.schema_versions ADD CONSTRAINT schema_versions_version_check CHECK(version IN (1,2));
CREATE TABLE clickstack_memory.retrieval_embeddings (
 project_id text COLLATE "C" NOT NULL,
 project_root text COLLATE "C" NOT NULL,
 kind text COLLATE "C" NOT NULL,
 record_id text COLLATE "C" NOT NULL,
 record_sha256 text NOT NULL CHECK(record_sha256 ~ '^[a-f0-9]{64}$'),
 chunk_sha256 text NOT NULL CHECK(chunk_sha256 ~ '^[a-f0-9]{64}$'),
 encoder_version integer NOT NULL CHECK(encoder_version=1),
 model_name text COLLATE "C" NOT NULL CHECK(model_name ~ '^[A-Za-z0-9._:/-]{1,192}$'),
 model_digest text COLLATE "C" NOT NULL CHECK(model_digest ~ '^[a-f0-9]{64}$'),
 dimensions integer NOT NULL CHECK(dimensions=1024),
 embedding public.vector(1024) NOT NULL CHECK(public.vector_dims(embedding)=1024 AND public.vector_norm(embedding)>0),
 PRIMARY KEY(project_id,project_root,kind,record_id,encoder_version,model_digest),
 FOREIGN KEY(project_id,project_root,kind,record_id) REFERENCES clickstack_memory.knowledge_records(project_id,project_root,kind,record_id)
);
ALTER TABLE clickstack_memory.retrieval_embeddings ENABLE ROW LEVEL SECURITY;
ALTER TABLE clickstack_memory.retrieval_embeddings FORCE ROW LEVEL SECURITY;
CREATE POLICY embedding_read ON clickstack_memory.retrieval_embeddings FOR SELECT
 USING(clickstack_memory.project_access(project_id,false));
CREATE POLICY embedding_write ON clickstack_memory.retrieval_embeddings FOR INSERT
 WITH CHECK(clickstack_memory.project_access(project_id,true));
REVOKE ALL ON clickstack_memory.retrieval_embeddings FROM PUBLIC;
GRANT SELECT,INSERT ON clickstack_memory.retrieval_embeddings TO clickstack_memory_client;
