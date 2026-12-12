#!/usr/bin/env python3
"""Generic bounded descriptor-relative file I/O. No language or application semantics."""
import base64
import ctypes
import errno
import hashlib
import json
import os
import re
import stat
import sys
import uuid

MAX_INPUT = 32 * 1024 * 1024
DIR_FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC
FILE_FLAGS = os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC | os.O_NONBLOCK

class Failure(Exception):
    pass

def require(condition, code):
    if not condition:
        raise Failure(code)

def closed(value, keys):
    require(isinstance(value, dict) and set(value) == set(keys), 'MOD_IO_SCHEMA')

def components(relative):
    require(isinstance(relative, str) and relative and not relative.startswith('/'), 'MOD_PATH')
    parts = relative.split('/')
    require(all(re.fullmatch(r'[A-Za-z0-9._-]+', p) and p not in ('.', '..') for p in parts), 'MOD_PATH')
    return parts

def directory(absolute):
    require(isinstance(absolute, str) and absolute.startswith('/') and os.path.normpath(absolute) == absolute, 'MOD_PATH')
    fd = os.open('/', DIR_FLAGS)
    try:
        for part in absolute.split('/')[1:]:
            if not part:
                continue
            child = os.open(part, DIR_FLAGS, dir_fd=fd)
            os.close(fd)
            fd = child
        return fd
    except BaseException:
        os.close(fd)
        raise

def identity(st):
    return [str(st.st_dev), str(st.st_ino)]

def read_file(root_fd, relative, limit):
    require(isinstance(limit, int) and 0 < limit <= 16777216, 'MOD_IO_SCHEMA')
    parts = components(relative)
    parent = os.dup(root_fd)
    fd = None
    try:
        for part in parts[:-1]:
            child = os.open(part, DIR_FLAGS, dir_fd=parent)
            os.close(parent)
            parent = child
        fd = os.open(parts[-1], FILE_FLAGS, dir_fd=parent)
        before = os.fstat(fd)
        require(stat.S_ISREG(before.st_mode), 'MOD_PATH')
        require(before.st_size <= limit, 'MOD_RESOURCE')
        data = bytearray()
        while len(data) <= limit:
            chunk = os.read(fd, min(65536, limit + 1 - len(data)))
            if not chunk:
                break
            data.extend(chunk)
        require(len(data) <= limit, 'MOD_RESOURCE')
        after = os.fstat(fd)
        require((before.st_size, before.st_mtime_ns, before.st_ctime_ns) ==
                (after.st_size, after.st_mtime_ns, after.st_ctime_ns), 'MOD_STALE_SOURCE')
        return bytes(data), identity(after)
    finally:
        if fd is not None:
            os.close(fd)
        os.close(parent)

def read(request):
    closed(request, ['operation', 'root', 'root_id', 'files', 'total_limit'])
    require(isinstance(request['files'], list) and 1 <= len(request['files']) <= 65, 'MOD_IO_SCHEMA')
    require(isinstance(request['total_limit'], int) and 0 < request['total_limit'] <= 18087936, 'MOD_IO_SCHEMA')
    root = directory(request['root'])
    try:
        root_id = identity(os.fstat(root))
        require(request['root_id'] is None or request['root_id'] == root_id, 'MOD_STALE_SOURCE')
        files = []
        total = 0
        seen = set()
        for row in request['files']:
            closed(row, ['path', 'limit'])
            data, file_id = read_file(root, row['path'], row['limit'])
            require(tuple(file_id) not in seen, 'MOD_PATH')
            seen.add(tuple(file_id))
            total += len(data)
            require(total <= request['total_limit'], 'MOD_RESOURCE')
            files.append({'path': row['path'], 'data': base64.b64encode(data).decode('ascii'),
                          'file_id': file_id, 'sha256': hashlib.sha256(data).hexdigest()})
        return {'root_id': root_id, 'files': files}
    finally:
        os.close(root)

def rename_exclusive(parent, old, new):
    libc = ctypes.CDLL(None, use_errno=True)
    if sys.platform == 'darwin' and hasattr(libc, 'renameatx_np'):
        function = libc.renameatx_np
        flag = 4  # RENAME_EXCL, Darwin sys/stdio.h.
    elif sys.platform.startswith('linux') and hasattr(libc, 'renameat2'):
        function = libc.renameat2
        flag = 1  # RENAME_NOREPLACE, Linux renameat2.
    else:
        raise Failure('MOD_PUBLISH_UNSUPPORTED')
    function.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
    function.restype = ctypes.c_int
    if function(parent, os.fsencode(old), parent, os.fsencode(new), flag) != 0:
        error = ctypes.get_errno()
        if error in (errno.ENOSYS, errno.EINVAL, errno.ENOTSUP):
            raise Failure('MOD_PUBLISH_UNSUPPORTED')
        if error in (errno.EEXIST, errno.ENOTEMPTY):
            raise Failure('MOD_OUTPUT_EXISTS')
        raise OSError(error, os.strerror(error))

def probe_fd(parent):
    name = '.module-probe-' + uuid.uuid4().hex
    fd = None
    try:
        os.mkdir(name, 0o700, dir_fd=parent)
        fd = os.open(name, DIR_FLAGS, dir_fd=parent)
        os.mkdir('source', 0o700, dir_fd=fd)
        os.mkdir('existing', 0o700, dir_fd=fd)
        try:
            rename_exclusive(fd, 'source', 'existing')
            raise Failure('MOD_PUBLISH_UNSUPPORTED')
        except Failure as error:
            require(str(error) == 'MOD_OUTPUT_EXISTS', 'MOD_PUBLISH_UNSUPPORTED')
        require(stat.S_ISDIR(os.stat('source', dir_fd=fd, follow_symlinks=False).st_mode), 'MOD_PUBLISH_UNSUPPORTED')
        rename_exclusive(fd, 'source', 'fresh')
        return {'primitive': 'renameatx_np:RENAME_EXCL' if sys.platform == 'darwin' else 'renameat2:RENAME_NOREPLACE',
                'existing_preserved': True, 'fresh_published': True}
    finally:
        if fd is not None:
            for child in ('source', 'existing', 'fresh'):
                try:
                    os.rmdir(child, dir_fd=fd)
                except FileNotFoundError:
                    pass
            os.close(fd)
            os.rmdir(name, dir_fd=parent)

def probe(request):
    closed(request, ['operation', 'parent'])
    parent = directory(request['parent'])
    try:
        return probe_fd(parent)
    finally:
        os.close(parent)

def confirm_parent(path, parent, code):
    current = None
    try:
        current = directory(path)
        require(identity(os.fstat(current)) == identity(os.fstat(parent)), code)
    except OSError:
        raise Failure(code)
    finally:
        if current is not None:
            os.close(current)

def file_stamp(st):
    return (st.st_dev, st.st_ino, st.st_mode, st.st_nlink, st.st_size,
            st.st_mtime_ns, st.st_ctime_ns)

def close_outputs(retained):
    for row in retained.values():
        os.close(row['fd'])

def confirm_outputs(parent, name, output, retained, code):
    try:
        require(identity(os.stat(name, dir_fd=parent, follow_symlinks=False)) ==
                identity(os.fstat(output)), code)
        require(set(os.listdir(output)) == set(retained), code)
        for file_name, row in retained.items():
            current = os.fstat(row['fd'])
            named = os.stat(file_name, dir_fd=output, follow_symlinks=False)
            require(file_stamp(current) == row['stamp'] and
                    file_stamp(named) == row['stamp'], code)
    except OSError:
        raise Failure(code)

def write_outputs(stage, files, retained):
    for name, data in files:
        fd = os.open(name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC, 0o600, dir_fd=stage)
        # Ownership is retained even if a partial write fails, for identity-only cleanup.
        retained[name] = {'fd': fd, 'stamp': None}
        view = memoryview(data)
        while view:
            count = os.write(fd, view)
            require(count > 0, 'MOD_IO_FAILURE')
            view = view[count:]
        retained[name]['stamp'] = file_stamp(os.fstat(fd))
        os.fsync(fd)
        require(file_stamp(os.fstat(fd)) == retained[name]['stamp'], 'MOD_OUTPUT_INTEGRITY')
    os.fsync(stage)

def read_output(output, name, limit, retained):
    fd = os.open(name, FILE_FLAGS, dir_fd=output)
    before = os.fstat(fd)
    retained[name] = {'fd': fd, 'stamp': file_stamp(before)}
    require(stat.S_ISREG(before.st_mode), 'MOD_OUTPUT_INTEGRITY')
    require(before.st_size <= limit, 'MOD_RESOURCE')
    data = bytearray()
    while len(data) <= limit:
        chunk = os.read(fd, min(65536, limit + 1 - len(data)))
        if not chunk:
            break
        data.extend(chunk)
    require(len(data) <= limit, 'MOD_RESOURCE')
    require(file_stamp(os.fstat(fd)) == retained[name]['stamp'], 'MOD_OUTPUT_INTEGRITY')
    os.fsync(fd)
    require(file_stamp(os.fstat(fd)) == retained[name]['stamp'], 'MOD_OUTPUT_INTEGRITY')
    return data

def publish(request):
    phase = {'moved': False}
    try:
        return publish_impl(request, phase)
    except BaseException:
        if phase['moved']:
            raise Failure('MOD_PUBLISH_OUTCOME_UNKNOWN')
        raise

def publish_impl(request, phase):
    closed(request, ['operation', 'parent', 'parent_id', 'name', 'source', 'files'])
    require(len(components(request['name'])) == 1, 'MOD_PATH')
    closed(request['source'], ['root', 'root_id', 'files', 'total_limit'])
    require(os.path.commonpath([request['source']['root'], request['parent']]) != request['source']['root'], 'MOD_OUTPUT_SOURCE')
    limits = {'program.json': 1048576, 'source-map.json': 16777216, 'link-audit.json': 262144}
    require(isinstance(request['files'], list) and len(request['files']) == 3, 'MOD_IO_SCHEMA')
    files = []
    seen = set()
    for row in request['files']:
        closed(row, ['name', 'data', 'sha256'])
        require(row['name'] in limits and row['name'] not in seen, 'MOD_IO_SCHEMA')
        seen.add(row['name'])
        require(isinstance(row['data'], str) and len(row['data']) <= 4 * ((limits[row['name']] + 2) // 3), 'MOD_RESOURCE')
        data = base64.b64decode(row['data'], validate=True)
        require(len(data) <= limits[row['name']], 'MOD_RESOURCE')
        require(hashlib.sha256(data).hexdigest() == row['sha256'], 'MOD_OUTPUT_INTEGRITY')
        files.append((row['name'], data))
    parent = directory(request['parent'])
    guard_name = '.' + request['name'] + '.module-publish-lock'
    stage_name = '.module-stage-' + uuid.uuid4().hex
    guard = stage = None
    retained = {}
    moved = False
    try:
        require(identity(os.fstat(parent)) == request['parent_id'], 'MOD_PUBLISH_PARENT_CHANGED')
        # Probe and all publication operations retain this exact admitted parent descriptor.
        probe_fd(parent)
        try:
            guard = os.open(guard_name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC, 0o600, dir_fd=parent)
        except FileExistsError:
            raise Failure('MOD_PUBLISH_BUSY')
        try:
            os.stat(request['name'], dir_fd=parent, follow_symlinks=False)
        except FileNotFoundError:
            pass
        else:
            raise Failure('MOD_OUTPUT_EXISTS')
        source = request['source']
        expected = source['files']
        snapshot = read({'operation': 'read', 'root': source['root'], 'root_id': source['root_id'],
                         'files': [{'path': row['path'], 'limit': row['limit']} for row in expected], 'total_limit': source['total_limit']})
        require(all(actual['sha256'] == pin['sha256'] for actual, pin in zip(snapshot['files'], expected)), 'MOD_STALE_SOURCE')
        os.mkdir(stage_name, 0o700, dir_fd=parent)
        stage = os.open(stage_name, DIR_FLAGS, dir_fd=parent)
        write_outputs(stage, files, retained)
        rename_exclusive(parent, stage_name, request['name'])
        moved = True
        phase['moved'] = True
        try:
            os.fsync(parent)
        except OSError:
            raise Failure('MOD_PUBLISH_OUTCOME_UNKNOWN')
        confirm_parent(request['parent'], parent, 'MOD_PUBLISH_OUTCOME_UNKNOWN')
        confirm_outputs(parent, request['name'], stage, retained, 'MOD_PUBLISH_OUTCOME_UNKNOWN')
        return {'published': True}
    finally:
        try:
            if stage is not None and not moved:
                for name, row in retained.items():
                    try:
                        named = os.stat(name, dir_fd=stage, follow_symlinks=False)
                        if identity(named) == identity(os.fstat(row['fd'])):
                            os.unlink(name, dir_fd=stage)
                    except FileNotFoundError:
                        pass
                try:
                    named_stage = os.stat(stage_name, dir_fd=parent, follow_symlinks=False)
                    if identity(named_stage) == identity(os.fstat(stage)):
                        os.rmdir(stage_name, dir_fd=parent)
                except FileNotFoundError:
                    pass
                except OSError as error:
                    # A foreign replacement/extra file is never removed for cleanup.
                    if error.errno not in (errno.ENOTEMPTY, errno.EEXIST):
                        raise
        finally:
            close_outputs(retained)
            if stage is not None:
                os.close(stage)
        if guard is not None:
            original = os.fstat(guard)
            try:
                current = os.stat(guard_name, dir_fd=parent, follow_symlinks=False)
                if identity(current) == identity(original):
                    os.unlink(guard_name, dir_fd=parent)
            finally:
                os.close(guard)
        os.close(parent)

def reconcile(request):
    closed(request, ['operation', 'parent', 'parent_id', 'name', 'files'])
    require(len(components(request['name'])) == 1, 'MOD_PATH')
    require(set(request['files']) == {'program.json', 'source-map.json', 'link-audit.json'}, 'MOD_IO_SCHEMA')
    parent = directory(request['parent'])
    output = None
    retained = {}
    try:
        require(identity(os.fstat(parent)) == request['parent_id'], 'MOD_PUBLISH_PARENT_CHANGED')
        output = os.open(request['name'], DIR_FLAGS, dir_fd=parent)
        require(set(os.listdir(output)) == set(request['files']), 'MOD_OUTPUT_INTEGRITY')
        limits = {'program.json': 1048576, 'source-map.json': 16777216, 'link-audit.json': 262144}
        for name, pin in request['files'].items():
            data = read_output(output, name, limits[name], retained)
            require(hashlib.sha256(data).hexdigest() == pin, 'MOD_OUTPUT_INTEGRITY')
        os.fsync(output)
        os.fsync(parent)
        confirm_parent(request['parent'], parent, 'MOD_PUBLISH_OUTCOME_UNKNOWN')
        confirm_outputs(parent, request['name'], output, retained, 'MOD_PUBLISH_OUTCOME_UNKNOWN')
        return {'reconciled': True}
    finally:
        close_outputs(retained)
        if output is not None:
            os.close(output)
        os.close(parent)

def main():
    raw = sys.stdin.buffer.read(MAX_INPUT + 1)
    require(len(raw) <= MAX_INPUT, 'MOD_RESOURCE')
    request = json.loads(raw.decode('utf-8'))
    operation = request.get('operation')
    if operation == 'probe':
        result = probe(request)
    elif operation == 'read':
        result = read(request)
    elif operation == 'publish':
        result = publish(request)
    elif operation == 'reconcile':
        result = reconcile(request)
    else:
        raise Failure('MOD_IO_SCHEMA')
    print(json.dumps({'ok': True, 'result': result}, separators=(',', ':')))

if __name__ == '__main__':
    try:
        main()
    except Failure as error:
        print(json.dumps({'ok': False, 'code': str(error)}, separators=(',', ':')))
        sys.exit(1)
    except (OSError, ValueError, TypeError, KeyError):
        print(json.dumps({'ok': False, 'code': 'MOD_PATH'}, separators=(',', ':')))
        sys.exit(1)
