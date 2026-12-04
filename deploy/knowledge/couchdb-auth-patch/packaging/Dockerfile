# Optional isolated candidate; not the default Compose image or configuration.
FROM couchdb:3.5.0@sha256:1c0a30a54535377bc9ae23f42efb1ca4e92abe796f78ec98b768ac1d5874cc1b AS compiler
USER root
COPY src/fabric_db_meta.erl /candidate/patched/src/fabric/src/fabric_db_meta.erl
COPY compile.eval checksums.sha256 /build/
RUN --network=none sha256sum -c /build/checksums.sha256 \
    && mkdir /out \
    && ROOTDIR=/opt/couchdb BINDIR=/opt/couchdb/erts-14.2.5.9/bin EMU=beam PROGNAME=erl \
       /opt/couchdb/erts-14.2.5.9/bin/erlexec +S 2:2 +SDcpu 1 +SDio 1 +A 1 \
       -boot /opt/couchdb/releases/start_clean -noshell -noinput \
       -eval "$(cat /build/compile.eval)" \
    && echo 'c79616939bd48e0269dcabfe6949038be533fa5bee79939264067cc9583c73bc  /out/fabric_db_meta.beam' | sha256sum -c -

FROM couchdb:3.5.0@sha256:1c0a30a54535377bc9ae23f42efb1ca4e92abe796f78ec98b768ac1d5874cc1b
COPY --chown=couchdb:couchdb --chmod=0644 couchdb.ini /opt/couchdb/etc/local.d/loklm.ini
COPY --from=compiler --chown=couchdb:couchdb --chmod=0644 /out/fabric_db_meta.beam /opt/couchdb/lib/fabric-3.5.0/ebin/fabric_db_meta.beam
COPY licenses/ /usr/share/doc/loklm-couchdb-auth-candidate/
LABEL org.loklm.candidate="couchdb-unanimous-security-denial" \
      org.loklm.couchdb.source="11f0d36438afef9f2d30b4192d709feed908046e" \
      org.loklm.couchdb.patch.sha256="7616d7de3444472858da57a6b9796832c2c35012c3bacaf1ca25600141e8c35d" \
      org.loklm.couchdb.beam.sha256="c79616939bd48e0269dcabfe6949038be533fa5bee79939264067cc9583c73bc"
