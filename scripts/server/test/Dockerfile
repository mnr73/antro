# A throwaway server for trying remote machines: SSH, git, and a stand-in for Claude Code.
FROM ubuntu:22.04
RUN apt-get update -qq \
    && apt-get install -qq -y --no-install-recommends openssh-server git ca-certificates >/dev/null \
    && useradd -m -s /bin/bash dev && mkdir -p /run/sshd
COPY fake-claude /usr/local/bin/claude
RUN chmod 755 /usr/local/bin/claude
USER dev
RUN git config --global user.name dev && git config --global user.email dev@example.invalid \
    && git init -q -b main ~/demo && echo '# demo' > ~/demo/README.md \
    && git -C ~/demo add . && git -C ~/demo commit -qm first
USER root
CMD ["/usr/sbin/sshd", "-D", "-e", "-o", "PasswordAuthentication=no"]
