#!/usr/bin/env bash
# Assemble a private guest without mounts, chroot or host root privileges.
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
work=$(realpath "$1")
cd "$work"
kernel=$(basename root/usr/lib/modules/*)
mkdir -p initrd/{bin,root,dev,sys,proc} assets
install -m755 "$src/init" initrd/init
cp root/usr/bin/busybox initrd/bin/
xz -dc root/usr/lib/modules/*/kernel/drivers/block/virtio_blk.ko.xz >initrd/virtio_blk.ko
(cd initrd && find . -print0 | cpio --null -o --owner=0:0 -H newc | gzip -n >../assets/boot.cpio.gz)
cp root/boot/vmlinuz-* assets/kernel
cd root
mkdir -p dev proc sys run var/{lib,log} etc/ssl/certs opt/lar root tmp DATA usr/libexec/docker/cli-plugins
for name in bin sbin lib; do ln -sfn "usr/$name" "$name"; done
ln -sfn /run var/run
ln -sfn busybox usr/bin/sh
for name in poweroff hostname; do ln -sfn busybox "usr/bin/$name"; done
for name in iptables iptables-save iptables-restore ip6tables ip6tables-save ip6tables-restore; do
    ln -sfn "${name/tables/tables-nft}" "usr/sbin/$name"
done
cat usr/share/ca-certificates/mozilla/*.crt >etc/ssl/certs/ca-certificates.crt
printf 'root:x:0:0:root:/root:/bin/sh\nnobody:x:65534:65534:nobody:/:/bin/false\n' >etc/passwd
printf 'root:x:0:\nnogroup:x:65534:\n' >etc/group
printf 'NAME=Debian\nID=debian\nVERSION_ID=13\n' >etc/os-release
printf '127.0.0.1 localhost laros\n::1 localhost\n' >etc/hosts
printf 'hosts: files dns\n' >etc/nsswitch.conf
install -m755 "$src/lar-init" usr/sbin/lar-init
tar -xzf "$work/lar.tar.gz" --strip-components=1 -C opt/lar
cd ..
depmod -b "$work/root" "$kernel"
truncate -s 0 guest.img
truncate -s 1024M guest.img
tar -C root --owner=0 --group=0 -cf - . | mke2fs -q -t ext4 -F -m 0 -E root_owner=0:0 -d - guest.img
